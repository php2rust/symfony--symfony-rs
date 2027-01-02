//! PropertyAccessorTest.php at symfony/property-access. Names and
//! assertions are PHPUnit's; data providers are functions called afresh
//! by each test (PHPUnit builds new objects per data set). Anonymous
//! classes are [`ClassDef`]s named as PHP names them
//! (`class@anonymous\0file:line$n`). testCacheSizeLimit, which reads private
//! properties, is the unit test `a_cache_keeps_the_newest_entries`.
//!
//! Upstream: symfony/property-access Tests/PropertyAccessorTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date;
use php2rs_compatibility_tools::date::object::{self, date_of};
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::datetime::{DateTime, DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::object::{
    ArrayIterator, ArrayObject, StdClass, is_instance,
};
use php2rs_compatibility_tools::value::reflection::{
    Binding, ClassInfo, PropertyKind, Visibility, engine,
};
use php2rs_compatibility_tools::value::serialize::{Classes, unserialize};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_property_access::exception::Class;
use php2rs_rustfony_property_access::property_accessor::{
    DISALLOW_MAGIC_METHODS, DO_NOT_THROW, MAGIC_CALL, MAGIC_GET, MAGIC_SET, THROW_ON_INVALID_INDEX,
    THROW_ON_INVALID_PROPERTY_PATH,
};
use php2rs_rustfony_property_access::{
    Error, PathArg, PropertyAccess, PropertyAccessor, PropertyAccessorInterface,
};
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_cache::array_adapter::StoredValue;
use symfony_property_info::{
    Context, PropertyReadInfo, PropertyReadInfoExtractor, PropertyWriteInfo,
    PropertyWriteInfoExtractor, ReadType, WriteType,
};
use symfony_type_info::Exception;

use crate::fixtures::{
    ClassDef, CustomPropertyPath, NS, This, array, array_object_contents, asymmetric_visibility,
    extended_uninitialized_property, getter, list, method, new_test_class, object, property,
    readonly_public_set, return_typed, s, setter, test_adder_remover_invalid_argument_length,
    test_adder_remover_invalid_methods, test_class_is_writable, test_class_magic_call,
    test_class_magic_get, test_class_set_value, test_class_static_property,
    test_class_static_property_array_object, test_class_static_property_with_accessors,
    test_class_static_property_with_magic_methods, test_class_type_error_inside_call,
    test_class_typed_property, test_ignore_void_accessor, test_plural_adder_remover_and_setter,
    test_plural_adder_remover_and_setter_same_singular_and_plural,
    test_public_property_dynamically_created, test_public_property_getter_on_object,
    test_public_property_getter_on_object_magic_get, test_singular_and_plural_props,
    ticket5775_object, traversable_array_object, type_hinted, uninitialized_object_property,
    uninitialized_private_property, uninitialized_property, unreferenceable_arrays,
    untyped_virtual_property,
};

fn set_up() -> PropertyAccessor {
    PropertyAccessor::default()
}

fn accessor(magic: i64, throw: i64) -> PropertyAccessor {
    PropertyAccessor::new(magic, throw, None, None, None)
}

fn cached_accessor(magic: i64, throw: i64) -> PropertyAccessor {
    PropertyAccessor::new(
        magic,
        throw,
        Some(Arc::new(ArrayAdapter::new())),
        None,
        None,
    )
}

fn p(path: &str) -> PathArg<'_> {
    PathArg::String(path)
}

/// `expectException($class)`: the error, for message checks.
#[track_caller]
fn expect_error<T: std::fmt::Debug>(result: Result<T, Error>, class: &str) -> Error {
    match result {
        Err(e) => {
            assert!(e.is_a(class), "{e} is not a {class}");
            e
        }
        Ok(v) => panic!("expected {class}, got {v:?}"),
    }
}

#[track_caller]
fn assert_same(expected: &Value, actual: &Value) {
    assert!(
        expected.identical(actual),
        "expected {expected:?}, got {actual:?}"
    );
}

fn anonymous(parent: &str, line: u32) -> String {
    format!("{parent}@anonymous\0/app/Tests/PropertyAccessorTest.php:{line}$0")
}

fn std_class_info() -> ClassInfo {
    StdClass::default()
        .class_info()
        .cloned()
        .expect("stdClass has a class description")
}

fn no_such_property() -> String {
    Class::NoSuchProperty.name()
}

fn no_such_index() -> String {
    Class::NoSuchIndex.name()
}

fn uninitialized() -> String {
    Class::UninitializedProperty.name()
}

fn invalid_argument() -> String {
    Class::InvalidArgument.name()
}

#[test]
fn testPrefersPropertyOverMethodWithSameNameAndRequiredArgs() {
    let info = ClassInfo::new(&anonymous("class", 63))
        .property(
            property("loaded", Visibility::Public)
                .typed("bool")
                .default_value(Value::Bool(true)),
        )
        .method(method("loaded(string arg): bool"));
    // Same name as property, but requires an argument: must NOT be called for reading
    let obj = ClassDef::new(info)
        .body("loaded", |_, _| {
            Err(Thrown::new(
                "RuntimeException",
                "Method should not be invoked during property read",
                0,
            ))
        })
        .value(&[]);

    assert_same(
        &Value::Bool(true),
        &set_up().get_value(&obj, p("loaded")).unwrap(),
    );
}

fn get_paths_with_missing_property() -> Vec<(Value, &'static str)> {
    vec![
        (object(&[("firstName", s("Bernhard"))]), "lastName"),
        (
            object(&[("property", object(&[("firstName", s("Bernhard"))]))]),
            "property.lastName",
        ),
        (
            array(&[("index", object(&[("firstName", s("Bernhard"))]))]),
            "[index].lastName",
        ),
        (new_test_class("Bernhard"), "protectedProperty"),
        (new_test_class("Bernhard"), "privateProperty"),
        (new_test_class("Bernhard"), "protectedAccessor"),
        (new_test_class("Bernhard"), "protectedIsAccessor"),
        (new_test_class("Bernhard"), "protectedHasAccessor"),
        (new_test_class("Bernhard"), "privateAccessor"),
        (new_test_class("Bernhard"), "privateIsAccessor"),
        (new_test_class("Bernhard"), "privateHasAccessor"),
        // Properties are not camelized
        (new_test_class("Bernhard"), "public_property"),
    ]
}

fn get_paths_with_missing_index() -> Vec<(Value, &'static str)> {
    vec![
        (array(&[("firstName", s("Bernhard"))]), "[lastName]"),
        (array(&[]), "[index][lastName]"),
        (array(&[("index", array(&[]))]), "[index][lastName]"),
        (
            array(&[("index", array(&[("firstName", s("Bernhard"))]))]),
            "[index][lastName]",
        ),
        (
            object(&[("property", array(&[("firstName", s("Bernhard"))]))]),
            "property[lastName]",
        ),
    ]
}

#[test]
fn testGetValue() {
    for (object_or_array, path, value) in get_valid_read_property_paths() {
        assert_same(
            &value,
            &set_up().get_value(&object_or_array, p(path)).unwrap(),
        );
    }
}

#[test]
fn testGetValueThrowsExceptionIfPropertyNotFound() {
    for (object_or_array, path) in get_paths_with_missing_property() {
        expect_error(
            set_up().get_value(&object_or_array, p(path)),
            &no_such_property(),
        );
    }
}

#[test]
fn testGetValueReturnsNullIfPropertyNotFoundAndExceptionIsDisabled() {
    for (object_or_array, path) in get_paths_with_missing_property() {
        let property_accessor = accessor(MAGIC_GET | MAGIC_SET, DO_NOT_THROW);

        let value = property_accessor
            .get_value(&object_or_array, p(path))
            .unwrap();
        assert!(value.is_null(), "{path}");
    }
}

#[test]
fn testGetValueThrowsNoExceptionIfIndexNotFound() {
    for (object_or_array, path) in get_paths_with_missing_index() {
        assert!(
            set_up()
                .get_value(&object_or_array, p(path))
                .unwrap()
                .is_null()
        );
    }
}

#[test]
fn testGetValueThrowsExceptionIfIndexNotFoundAndIndexExceptionsEnabled() {
    for (object_or_array, path) in get_paths_with_missing_index() {
        let property_accessor = accessor(
            DISALLOW_MAGIC_METHODS,
            THROW_ON_INVALID_INDEX | THROW_ON_INVALID_PROPERTY_PATH,
        );

        expect_error(
            property_accessor.get_value(&object_or_array, p(path)),
            &no_such_index(),
        );
    }
}

#[test]
fn testGetValueThrowsExceptionIfUninitializedProperty() {
    let e = expect_error(
        set_up().get_value(&uninitialized_property().value(&[]), p("uninitialized")),
        &uninitialized(),
    );
    assert_eq!(
        "The property \"Symfony\\Component\\PropertyAccess\\Tests\\Fixtures\\UninitializedProperty::$uninitialized\" is not readable because it is typed \"string\". You should initialize it or declare a default value instead.",
        e.message
    );
}

#[test]
fn testGetValueThrowsExceptionIfUninitializedPropertyWithGetter() {
    let e = expect_error(
        set_up().get_value(
            &uninitialized_private_property().value(&[]),
            p("uninitialized"),
        ),
        &uninitialized(),
    );
    assert_eq!(
        "The method \"Symfony\\Component\\PropertyAccess\\Tests\\Fixtures\\UninitializedPrivateProperty::getUninitialized()\" returned \"null\", but expected type \"array\". Did you forget to initialize a property or to make the return type nullable using \"?array\"?",
        e.message
    );
}

#[test]
fn testGetValueThrowsExceptionIfUninitializedPropertyWithGetterOfAnonymousClass() {
    let info = ClassInfo::new(&anonymous("class", 167))
        .property(property("uninitialized", Visibility::Private))
        .method(method("getUninitialized(): array"));
    let object = ClassDef::new(info)
        .body("getUninitialized", getter("uninitialized"))
        .value(&[]);

    let e = expect_error(
        set_up().get_value(&object, p("uninitialized")),
        &uninitialized(),
    );
    assert_eq!(
        "The method \"class@anonymous::getUninitialized()\" returned \"null\", but expected type \"array\". Did you forget to initialize a property or to make the return type nullable using \"?array\"?",
        e.message
    );
}

#[test]
fn testGetValueThrowsExceptionIfUninitializedNotNullablePropertyWithGetterOfAnonymousClass() {
    let info = ClassInfo::new(&anonymous("class", 183))
        .property(property("uninitialized", Visibility::Private).typed("string"))
        .method(method("getUninitialized(): string"));
    let object = ClassDef::new(info)
        .body("getUninitialized", getter("uninitialized"))
        .value(&[]);

    let e = expect_error(
        set_up().get_value(&object, p("uninitialized")),
        &uninitialized(),
    );
    assert_eq!(
        "The property \"class@anonymous::$uninitialized\" is not readable because it is typed \"string\". You should initialize it or declare a default value instead.",
        e.message
    );
}

#[test]
fn testGetValueThrowsExceptionIfUninitializedPropertyOfAnonymousClass() {
    let info = ClassInfo::new(&anonymous("class", 197))
        .property(property("uninitialized", Visibility::Public).typed("string"));
    let object = ClassDef::new(info).value(&[]);

    let e = expect_error(
        set_up().get_value(&object, p("uninitialized")),
        &uninitialized(),
    );
    assert_eq!(
        "The property \"class@anonymous::$uninitialized\" is not readable because it is typed \"string\". You should initialize it or declare a default value instead.",
        e.message
    );
}

#[test]
fn testGetValueThrowsExceptionIfUninitializedNotNullableOfParentClass() {
    let e = expect_error(
        set_up().get_value(
            &extended_uninitialized_property().value(&[]),
            p("uninitialized"),
        ),
        &uninitialized(),
    );
    assert_eq!(
        "The property \"Symfony\\Component\\PropertyAccess\\Tests\\Fixtures\\UninitializedProperty::$uninitialized\" is not readable because it is typed \"string\". You should initialize it or declare a default value instead.",
        e.message
    );
}

#[test]
fn testGetValueThrowsExceptionIfUninitializedNotNullablePropertyWithGetterOfParentClass() {
    let e = expect_error(
        set_up().get_value(
            &extended_uninitialized_property().value(&[]),
            p("privateUninitialized"),
        ),
        &uninitialized(),
    );
    assert_eq!(
        "The property \"Symfony\\Component\\PropertyAccess\\Tests\\Fixtures\\UninitializedProperty::$privateUninitialized\" is not readable because it is typed \"string\". You should initialize it or declare a default value instead.",
        e.message
    );
}

#[test]
fn testGetValueThrowsExceptionIfUninitializedPropertyWithGetterOfAnonymousStdClass() {
    let info = ClassInfo::new(&anonymous("stdClass", 224))
        .extends(&std_class_info())
        .property(property("uninitialized", Visibility::Private))
        .method(method("getUninitialized(): array"));
    let object = ClassDef::new(info)
        .body("getUninitialized", getter("uninitialized"))
        .value(&[]);

    let e = expect_error(
        set_up().get_value(&object, p("uninitialized")),
        &uninitialized(),
    );
    assert_eq!(
        "The method \"stdClass@anonymous::getUninitialized()\" returned \"null\", but expected type \"array\". Did you forget to initialize a property or to make the return type nullable using \"?array\"?",
        e.message
    );
}

#[test]
fn testGetValueThrowsExceptionIfUninitializedPropertyWithGetterOfAnonymousChildClass() {
    let parent = uninitialized_private_property();
    let object =
        ClassDef::extending(ClassInfo::new(&anonymous(&parent.info.name, 241)), &parent).value(&[]);

    let e = expect_error(
        set_up().get_value(&object, p("uninitialized")),
        &uninitialized(),
    );
    assert_eq!(
        "The method \"Symfony\\Component\\PropertyAccess\\Tests\\Fixtures\\UninitializedPrivateProperty@anonymous::getUninitialized()\" returned \"null\", but expected type \"array\". Did you forget to initialize a property or to make the return type nullable using \"?array\"?",
        e.message
    );
}

#[test]
fn testGetValueThrowsExceptionIfNotArrayAccess() {
    expect_error(
        set_up().get_value(&StdClass::object(PhpArray::new()), p("[index]")),
        &no_such_index(),
    );
}

#[test]
fn testGetValueReadsMagicGet() {
    assert_same(
        &s("Bernhard"),
        &set_up()
            .get_value(
                &test_class_magic_get().value(&[s("Bernhard")]),
                p("magicProperty"),
            )
            .unwrap(),
    );
}

#[test]
fn testGetValueIgnoresMagicGet() {
    let property_accessor = PropertyAccessor::new(
        DISALLOW_MAGIC_METHODS,
        THROW_ON_INVALID_PROPERTY_PATH,
        None,
        None,
        None,
    );

    expect_error(
        property_accessor.get_value(
            &test_class_magic_get().value(&[s("Bernhard")]),
            p("magicProperty"),
        ),
        &no_such_property(),
    );
}

#[test]
fn testGetValueReadsArrayWithMissingIndexForCustomPropertyPath() {
    let object = ArrayObject::default();
    let object = Value::new_object(object);
    let array = array(&[("child", array(&[("index", object.clone())]))]);

    assert!(
        set_up()
            .get_value(&array, p("[child][index][foo][bar]"))
            .unwrap()
            .is_null()
    );
    let Value::Object(object) = object else {
        unreachable!()
    };
    let copy = object.downcast_ref::<ArrayObject>().unwrap().storage();
    assert!(copy.is_empty());
}

// https://github.com/symfony/symfony/pull/4450
#[test]
fn testGetValueReadsMagicGetThatReturnsConstant() {
    assert_same(
        &s("constant value"),
        &set_up()
            .get_value(
                &test_class_magic_get().value(&[s("Bernhard")]),
                p("constantMagicProperty"),
            )
            .unwrap(),
    );
}

#[test]
fn testGetValueNotModifyObject() {
    let object = object(&[("firstName", list(&[s("Bernhard")]))]);

    assert!(
        set_up()
            .get_value(&object, p("firstName[1]"))
            .unwrap()
            .is_null()
    );
    let Value::Object(o) = &object else {
        unreachable!()
    };
    assert_same(&list(&[s("Bernhard")]), &o.property(b"firstName").unwrap());
}

#[test]
fn testGetValueNotModifyObjectException() {
    let property_accessor = accessor(
        DISALLOW_MAGIC_METHODS,
        THROW_ON_INVALID_INDEX | THROW_ON_INVALID_PROPERTY_PATH,
    );
    let object = object(&[("firstName", list(&[s("Bernhard")]))]);

    if let Err(e) = property_accessor.get_value(&object, p("firstName[1]")) {
        assert!(e.is_a(&no_such_index()), "{e}");
    }

    let Value::Object(o) = &object else {
        unreachable!()
    };
    assert_same(&list(&[s("Bernhard")]), &o.property(b"firstName").unwrap());
}

#[test]
fn testGetValueDoesNotReadMagicCallByDefault() {
    expect_error(
        set_up().get_value(
            &test_class_magic_call().value(&[s("Bernhard")]),
            p("magicCallProperty"),
        ),
        &no_such_property(),
    );
}

#[test]
fn testGetValueReadsMagicCallIfEnabled() {
    let property_accessor = accessor(
        MAGIC_GET | MAGIC_SET | MAGIC_CALL,
        THROW_ON_INVALID_PROPERTY_PATH,
    );

    assert_same(
        &s("Bernhard"),
        &property_accessor
            .get_value(
                &test_class_magic_call().value(&[s("Bernhard")]),
                p("magicCallProperty"),
            )
            .unwrap(),
    );
}

// https://github.com/symfony/symfony/pull/4450
#[test]
fn testGetValueReadsMagicCallThatReturnsConstant() {
    let property_accessor = accessor(MAGIC_CALL, THROW_ON_INVALID_PROPERTY_PATH);

    assert_same(
        &s("constant value"),
        &property_accessor
            .get_value(
                &test_class_magic_call().value(&[s("Bernhard")]),
                p("constantMagicCallProperty"),
            )
            .unwrap(),
    );
}

#[test]
fn testSetValue() {
    for (mut object_or_array, path, _) in get_valid_write_property_paths() {
        let property_accessor = set_up();
        property_accessor
            .set_value(&mut object_or_array, p(path), s("Updated"))
            .unwrap();

        assert_same(
            &s("Updated"),
            &property_accessor
                .get_value(&object_or_array, p(path))
                .unwrap(),
        );
    }
}

#[test]
fn testSetValueThrowsExceptionIfPropertyNotFound() {
    for (mut object_or_array, path) in get_paths_with_missing_property() {
        expect_error(
            set_up().set_value(&mut object_or_array, p(path), s("Updated")),
            &no_such_property(),
        );
    }
}

#[test]
fn testSetValueThrowsNoExceptionIfIndexNotFound() {
    for (mut object_or_array, path) in get_paths_with_missing_index() {
        let property_accessor = set_up();
        property_accessor
            .set_value(&mut object_or_array, p(path), s("Updated"))
            .unwrap();

        assert_same(
            &s("Updated"),
            &property_accessor
                .get_value(&object_or_array, p(path))
                .unwrap(),
        );
    }
}

#[test]
fn testSetValueThrowsNoExceptionIfIndexNotFoundAndIndexExceptionsEnabled() {
    for (mut object_or_array, path) in get_paths_with_missing_index() {
        let property_accessor = accessor(
            DISALLOW_MAGIC_METHODS,
            THROW_ON_INVALID_INDEX | THROW_ON_INVALID_PROPERTY_PATH,
        );
        property_accessor
            .set_value(&mut object_or_array, p(path), s("Updated"))
            .unwrap();

        assert_same(
            &s("Updated"),
            &property_accessor
                .get_value(&object_or_array, p(path))
                .unwrap(),
        );
    }
}

#[test]
fn testSetValueThrowsExceptionIfNotArrayAccess() {
    let mut object = StdClass::object(PhpArray::new());

    expect_error(
        set_up().set_value(&mut object, p("[index]"), s("Updated")),
        &no_such_index(),
    );
}

#[test]
fn testSetValueUpdatesMagicSet() {
    let mut author = test_class_magic_get().value(&[s("Bernhard")]);

    set_up()
        .set_value(&mut author, p("magicProperty"), s("Updated"))
        .unwrap();

    let Value::Object(o) = &author else {
        unreachable!()
    };
    let value = php2rs_compatibility_tools::value::reflection::engine::call(
        o,
        "__get",
        &[s("magicProperty")],
    )
    .unwrap();
    assert_same(&s("Updated"), &value);
}

#[test]
fn testSetValueIgnoresMagicSet() {
    let property_accessor = accessor(DISALLOW_MAGIC_METHODS, THROW_ON_INVALID_PROPERTY_PATH);

    let mut author = test_class_magic_get().value(&[s("Bernhard")]);

    expect_error(
        property_accessor.set_value(&mut author, p("magicProperty"), s("Updated")),
        &no_such_property(),
    );
}

#[test]
fn testSetValueThrowsExceptionIfThereAreMissingParameters() {
    let mut object = new_test_class("Bernhard");

    expect_error(
        set_up().set_value(
            &mut object,
            p("publicAccessorWithMoreRequiredParameters"),
            s("Updated"),
        ),
        &no_such_property(),
    );
}

#[test]
fn testSetValueDoesNotUpdateMagicCallByDefault() {
    let mut author = test_class_magic_call().value(&[s("Bernhard")]);

    expect_error(
        set_up().set_value(&mut author, p("magicCallProperty"), s("Updated")),
        &no_such_property(),
    );
}

#[test]
fn testSetValueUpdatesMagicCallIfEnabled() {
    let property_accessor = accessor(MAGIC_CALL, THROW_ON_INVALID_PROPERTY_PATH);

    let mut author = test_class_magic_call().value(&[s("Bernhard")]);

    property_accessor
        .set_value(&mut author, p("magicCallProperty"), s("Updated"))
        .unwrap();

    let Value::Object(o) = &author else {
        unreachable!()
    };
    let value = php2rs_compatibility_tools::value::reflection::engine::call(
        o,
        "__call",
        &[s("getMagicCallProperty"), Value::Array(PhpArray::new())],
    )
    .unwrap();
    assert_same(&s("Updated"), &value);
}

#[test]
fn testGetValueWhenArrayValueIsNull() {
    let property_accessor = accessor(
        DISALLOW_MAGIC_METHODS,
        THROW_ON_INVALID_INDEX | THROW_ON_INVALID_PROPERTY_PATH,
    );
    let value = array(&[("index", array(&[("nullable", Value::Null)]))]);
    assert!(
        property_accessor
            .get_value(&value, p("[index][nullable]"))
            .unwrap()
            .is_null()
    );
}

#[test]
fn testIsReadable() {
    for (object_or_array, path, _) in get_valid_read_property_paths() {
        assert!(
            set_up().is_readable(&object_or_array, p(path)).unwrap(),
            "{path}"
        );
    }
}

#[test]
fn testIsReadableThrowsOnInvalidPropertyPath() {
    let property_accessor = cached_accessor(DISALLOW_MAGIC_METHODS, DO_NOT_THROW);
    let object = StdClass::object(PhpArray::new());

    for _ in 0..2 {
        let error = property_accessor
            .is_readable(&object, p("foo[bar"))
            .unwrap_err();
        assert_eq!(Class::InvalidPropertyPath, error.class);
    }
}

#[test]
fn testIsReadableReturnsFalseIfPropertyNotFound() {
    for (object_or_array, path) in get_paths_with_missing_property() {
        assert!(
            !set_up().is_readable(&object_or_array, p(path)).unwrap(),
            "{path}"
        );
    }
}

#[test]
fn testIsReadableReturnsTrueIfIndexNotFound() {
    for (object_or_array, path) in get_paths_with_missing_index() {
        // Non-existing indices can be read. In this case, null is returned
        assert!(
            set_up().is_readable(&object_or_array, p(path)).unwrap(),
            "{path}"
        );
    }
}

#[test]
fn testIsReadableReturnsFalseIfIndexNotFoundAndIndexExceptionsEnabled() {
    for (object_or_array, path) in get_paths_with_missing_index() {
        let property_accessor = accessor(
            DISALLOW_MAGIC_METHODS,
            THROW_ON_INVALID_INDEX | THROW_ON_INVALID_PROPERTY_PATH,
        );

        // When exceptions are enabled, non-existing indices cannot be read
        assert!(
            !property_accessor
                .is_readable(&object_or_array, p(path))
                .unwrap(),
            "{path}"
        );
    }
}

#[test]
fn testIsReadableRecognizesMagicGet() {
    assert!(
        set_up()
            .is_readable(
                &test_class_magic_get().value(&[s("Bernhard")]),
                p("magicProperty")
            )
            .unwrap()
    );
}

#[test]
fn testIsReadableDoesNotRecognizeMagicCallByDefault() {
    assert!(
        !set_up()
            .is_readable(
                &test_class_magic_call().value(&[s("Bernhard")]),
                p("magicCallProperty")
            )
            .unwrap()
    );
}

#[test]
fn testIsReadableRecognizesMagicCallIfEnabled() {
    let property_accessor = accessor(MAGIC_CALL, THROW_ON_INVALID_PROPERTY_PATH);

    assert!(
        property_accessor
            .is_readable(
                &test_class_magic_call().value(&[s("Bernhard")]),
                p("magicCallProperty")
            )
            .unwrap()
    );
}

#[test]
fn testIsWritable() {
    for (object_or_array, path, _) in get_valid_write_property_paths() {
        assert!(
            set_up().is_writable(&object_or_array, p(path)).unwrap(),
            "{path}"
        );
    }
}

#[test]
fn testIsWritableReturnsFalseIfPropertyNotFound() {
    for (object_or_array, path) in get_paths_with_missing_property() {
        assert!(
            !set_up().is_writable(&object_or_array, p(path)).unwrap(),
            "{path}"
        );
    }
}

#[test]
fn testIsWritableReturnsTrueIfIndexNotFound() {
    for (object_or_array, path) in get_paths_with_missing_index() {
        // Non-existing indices can be written. Arrays are created on-demand.
        assert!(
            set_up().is_writable(&object_or_array, p(path)).unwrap(),
            "{path}"
        );
    }
}

#[test]
fn testIsWritableReturnsTrueIfIndexNotFoundAndIndexExceptionsEnabled() {
    for (object_or_array, path) in get_paths_with_missing_index() {
        let property_accessor = accessor(
            DISALLOW_MAGIC_METHODS,
            THROW_ON_INVALID_INDEX | THROW_ON_INVALID_PROPERTY_PATH,
        );

        // Non-existing indices can be written even if exceptions are enabled
        assert!(
            property_accessor
                .is_writable(&object_or_array, p(path))
                .unwrap(),
            "{path}"
        );
    }
}

#[test]
fn testIsWritableRecognizesMagicSet() {
    assert!(
        set_up()
            .is_writable(
                &test_class_magic_get().value(&[s("Bernhard")]),
                p("magicProperty")
            )
            .unwrap()
    );
}

#[test]
fn testIsWritableDoesNotRecognizeMagicCallByDefault() {
    assert!(
        !set_up()
            .is_writable(
                &test_class_magic_call().value(&[s("Bernhard")]),
                p("magicCallProperty")
            )
            .unwrap()
    );
}

#[test]
fn testIsWritableRecognizesMagicCallIfEnabled() {
    let property_accessor = accessor(MAGIC_CALL, THROW_ON_INVALID_PROPERTY_PATH);

    assert!(
        property_accessor
            .is_writable(
                &test_class_magic_call().value(&[s("Bernhard")]),
                p("magicCallProperty")
            )
            .unwrap()
    );
}

fn get_valid_write_property_paths() -> Vec<(Value, &'static str, Value)> {
    vec![
        (list(&[s("Bernhard"), s("Schussek")]), "[0]", s("Bernhard")),
        (list(&[s("Bernhard"), s("Schussek")]), "[1]", s("Schussek")),
        (
            array(&[("firstName", s("Bernhard"))]),
            "[firstName]",
            s("Bernhard"),
        ),
        (
            array(&[("index", array(&[("firstName", s("Bernhard"))]))]),
            "[index][firstName]",
            s("Bernhard"),
        ),
        (
            object(&[("firstName", s("Bernhard"))]),
            "firstName",
            s("Bernhard"),
        ),
        (
            object(&[("first.Name", s("Bernhard"))]),
            "first.Name",
            s("Bernhard"),
        ),
        (
            object(&[("property", array(&[("firstName", s("Bernhard"))]))]),
            "property[firstName]",
            s("Bernhard"),
        ),
        (
            array(&[("index", object(&[("firstName", s("Bernhard"))]))]),
            "[index].firstName",
            s("Bernhard"),
        ),
        (
            object(&[("property", object(&[("firstName", s("Bernhard"))]))]),
            "property.firstName",
            s("Bernhard"),
        ),
        // Accessor methods
        (new_test_class("Bernhard"), "publicProperty", s("Bernhard")),
        (new_test_class("Bernhard"), "publicAccessor", s("Bernhard")),
        (
            new_test_class("Bernhard"),
            "publicAccessorWithDefaultValue",
            s("Bernhard"),
        ),
        (
            new_test_class("Bernhard"),
            "publicAccessorWithRequiredAndDefaultValue",
            s("Bernhard"),
        ),
        (
            new_test_class("Bernhard"),
            "publicIsAccessor",
            s("Bernhard"),
        ),
        (
            new_test_class("Bernhard"),
            "publicHasAccessor",
            s("Bernhard"),
        ),
        (new_test_class("Bernhard"), "publicGetSetter", s("Bernhard")),
        (
            new_test_class("Bernhard"),
            "publicCanAccessor",
            s("Bernhard"),
        ),
        // Methods are camelized
        (new_test_class("Bernhard"), "public_accessor", s("Bernhard")),
        (
            new_test_class("Bernhard"),
            "_public_accessor",
            s("Bernhard"),
        ),
        // Missing indices
        (
            array(&[("index", array(&[]))]),
            "[index][firstName]",
            Value::Null,
        ),
        (
            array(&[("root", array(&[("index", array(&[]))]))]),
            "[root][index][firstName]",
            Value::Null,
        ),
        // Special chars
        (
            array(&[("%!@$§.", s("Bernhard"))]),
            "[%!@$§.]",
            s("Bernhard"),
        ),
        (
            array(&[("index", array(&[("%!@$§.", s("Bernhard"))]))]),
            "[index][%!@$§.]",
            s("Bernhard"),
        ),
        (object(&[("%!@$§", s("Bernhard"))]), "%!@$§", s("Bernhard")),
        (
            object(&[("property", object(&[("%!@$§", s("Bernhard"))]))]),
            "property.%!@$§",
            s("Bernhard"),
        ),
        // nested objects and arrays
        (
            array(&[("foo", new_test_class("bar"))]),
            "[foo].publicGetSetter",
            s("bar"),
        ),
        (
            new_test_class(array(&[("foo", s("bar"))])),
            "publicGetSetter[foo]",
            s("bar"),
        ),
        (
            new_test_class(new_test_class("bar")),
            "publicGetter.publicGetSetter",
            s("bar"),
        ),
        (
            new_test_class(array(&[("foo", new_test_class("bar"))])),
            "publicGetter[foo].publicGetSetter",
            s("bar"),
        ),
        (
            new_test_class(new_test_class(new_test_class("bar"))),
            "publicGetter.publicGetter.publicGetSetter",
            s("bar"),
        ),
        (
            new_test_class(array(&[("foo", array(&[("baz", new_test_class("bar"))]))])),
            "publicGetter[foo][baz].publicGetSetter",
            s("bar"),
        ),
    ]
}

fn get_valid_read_property_paths() -> Vec<(Value, &'static str, Value)> {
    let mut paths = get_valid_write_property_paths();

    // Optional paths can only be read and can't be written to.
    paths.extend([
        (object(&[]), "foo?", Value::Null),
        (
            object(&[("foo", object(&[("firstName", s("Bernhard"))]))]),
            "foo.bar?",
            Value::Null,
        ),
        (
            object(&[("foo", object(&[("firstName", s("Bernhard"))]))]),
            "foo.bar?.baz?",
            Value::Null,
        ),
        (object(&[("foo", Value::Null)]), "foo?.bar", Value::Null),
        (object(&[("foo", Value::Null)]), "foo?.bar.baz", Value::Null),
        (
            object(&[("foo", object(&[("bar", Value::Null)]))]),
            "foo?.bar?.baz",
            Value::Null,
        ),
        (
            object(&[("foo", object(&[("bar", Value::Null)]))]),
            "foo.bar?.baz",
            Value::Null,
        ),
    ]);

    paths.extend(get_null_safe_index_paths());
    paths
}

fn get_null_safe_index_paths() -> Vec<(Value, &'static str, Value)> {
    vec![
        (
            object(&[("foo", array(&[("bar", Value::Null)]))]),
            "foo[bar?].baz",
            Value::Null,
        ),
        (array(&[]), "[foo?]", Value::Null),
        (
            array(&[("foo", array(&[("firstName", s("Bernhard"))]))]),
            "[foo][bar?]",
            Value::Null,
        ),
        (
            array(&[("foo", array(&[("firstName", s("Bernhard"))]))]),
            "[foo][bar?][baz?]",
            Value::Null,
        ),
    ]
}

#[test]
fn testNullSafeIndexWithThrowOnInvalidIndex() {
    for (object_or_array, path, value) in get_null_safe_index_paths() {
        let property_accessor = accessor(
            DISALLOW_MAGIC_METHODS,
            THROW_ON_INVALID_INDEX | THROW_ON_INVALID_PROPERTY_PATH,
        );

        assert_same(
            &value,
            &property_accessor
                .get_value(&object_or_array, p(path))
                .unwrap(),
        );
    }
}

fn call(object: &Value, method: &str) -> Value {
    let Value::Object(o) = object else {
        panic!("not an object");
    };
    php2rs_compatibility_tools::value::reflection::engine::call(o, method, &[]).unwrap()
}

#[test]
fn testTicket5755() {
    let mut object = ticket5775_object().value(&[]);

    set_up()
        .set_value(&mut object, p("property"), s("foobar"))
        .unwrap();

    assert_same(&s("foobar"), &call(&object, "getProperty"));
}

#[test]
fn testSetValueDeepWithMagicGetter() {
    let mut obj = test_class_magic_get().value(&[s("foo")]);
    let Value::Object(o) = &obj else {
        unreachable!()
    };
    o.property_store().unwrap().set(
        "publicProperty",
        array(&[("foo", array(&[("bar", s("some_value"))]))]),
    );
    set_up()
        .set_value(&mut obj, p("publicProperty[foo][bar]"), s("Updated"))
        .unwrap();
    let Value::Object(o) = &obj else {
        unreachable!()
    };
    assert_same(
        &array(&[("foo", array(&[("bar", s("Updated"))]))]),
        &o.property_store().unwrap().get("publicProperty").unwrap(),
    );
}

fn get_reference_chain_objects_for_set_value() -> Vec<(Value, &'static str, Value)> {
    let set_value = test_class_set_value();
    vec![
        (
            array(&[("a", array(&[("b", array(&[("c", s("old-value"))]))]))]),
            "[a][b][c]",
            s("new-value"),
        ),
        (
            set_value.value(&[set_value.value(&[s("old-value")])]),
            "value.value",
            s("new-value"),
        ),
        (
            set_value.value(&[array(&[(
                "a",
                array(&[("b", array(&[("c", set_value.value(&[s("old-value")]))]))]),
            )])]),
            "value[a][b][c].value",
            s("new-value"),
        ),
        (
            set_value.value(&[array(&[("a", array(&[("b", s("old-value"))]))])]),
            "value[a][b]",
            s("new-value"),
        ),
        (
            Value::new_object(ArrayIterator::new(
                match array(&[("a", array(&[("b", array(&[("c", s("old-value"))]))]))]) {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                },
            )),
            "[a][b][c]",
            s("new-value"),
        ),
    ]
}

#[test]
fn testSetValueForReferenceChainIssue() {
    for (mut object, path, value) in get_reference_chain_objects_for_set_value() {
        let property_accessor = set_up();
        property_accessor
            .set_value(&mut object, p(path), value.clone())
            .unwrap();

        let read = property_accessor.get_value(&object, p(path)).unwrap();
        assert!(
            php2rs_compatibility_tools::value::compare::loose_equals(&value, &read),
            "{path}: {read:?}"
        );
    }
}

fn get_reference_chain_objects_for_is_writable() -> Vec<(Value, &'static str, bool)> {
    let is_writable = test_class_is_writable();
    vec![
        (
            is_writable.value(&[array(&[("a", array(&[("b", s("old-value"))]))])]),
            "value[a][b]",
            false,
        ),
        (
            is_writable.value(&[Value::new_object(ArrayIterator::new(
                match array(&[("a", array(&[("b", s("old-value"))]))]) {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                },
            ))]),
            "value[a][b]",
            true,
        ),
        (
            is_writable.value(&[array(&[(
                "a",
                array(&[(
                    "b",
                    array(&[("c", test_class_set_value().value(&[s("old-value")]))]),
                )]),
            )])]),
            "value[a][b][c].value",
            true,
        ),
    ]
}

#[test]
fn testIsWritableForReferenceChainIssue() {
    for (object, path, value) in get_reference_chain_objects_for_is_writable() {
        assert_eq!(
            value,
            set_up().is_writable(&object, p(path)).unwrap(),
            "{path}"
        );
    }
}

#[test]
fn testThrowTypeError() {
    let mut object = type_hinted().value(&[]);

    let e = expect_error(
        set_up().set_value(
            &mut object,
            p("date"),
            s("This is a string, \\DateTimeImmutable expected."),
        ),
        &invalid_argument(),
    );
    assert!(
        e.message.contains(
            "Expected argument of type \"DateTimeImmutable\", \"string\" given at property path \"date\""
        ),
        "{}",
        e.message
    );
}

#[test]
fn testThrowTypeErrorWithNullArgument() {
    let mut object = type_hinted().value(&[]);

    let e = expect_error(
        set_up().set_value(&mut object, p("date"), Value::Null),
        &invalid_argument(),
    );
    assert!(
        e.message
            .contains("Expected argument of type \"DateTimeImmutable\", \"null\" given"),
        "{}",
        e.message
    );
}

#[test]
fn testSetTypeHint() {
    let date = DateTimeImmutable::object(DateTimeImmutable::now(TimeZone::Utc));
    let mut object = type_hinted().value(&[]);

    set_up()
        .set_value(&mut object, p("date"), date.clone())
        .unwrap();
    assert_same(&date, &call(&object, "getDate"));
}

#[test]
fn testArrayNotBeeingOverwritten() {
    let value = array(&[("value1", s("foo")), ("value2", s("bar"))]);
    let mut object = new_test_class(value);

    let property_accessor = set_up();
    property_accessor
        .set_value(&mut object, p("publicAccessor[value2]"), s("baz"))
        .unwrap();
    assert_same(
        &s("baz"),
        &property_accessor
            .get_value(&object, p("publicAccessor[value2]"))
            .unwrap(),
    );
    assert_same(
        &array(&[("value1", s("foo")), ("value2", s("baz"))]),
        &call(&object, "getPublicAccessor"),
    );
}

#[test]
fn testSetValueUpdatesArrayPropertiesInPlace() {
    let info = ClassInfo::new(&anonymous("class", 752))
        .property(
            property("items", Visibility::Public).default_value(array(&[("a", Value::Int(1))])),
        )
        .property(property("setterCalls", Visibility::Public).default_value(Value::Int(0)))
        .method(method("setItems(array items): void"));
    let mut object = ClassDef::new(info)
        .body("setItems", |this, args| {
            this.set("setterCalls", Value::Int(1));
            this.set("items", args[0].clone());
            Ok(Value::Null)
        })
        .value(&[]);

    set_up()
        .set_value(&mut object, p("items[b]"), Value::Int(2))
        .unwrap();

    let get = |name| set_up().get_value(&object, p(name)).unwrap();
    assert_same(
        &array(&[("a", Value::Int(1)), ("b", Value::Int(2))]),
        &get("items"),
    );
    assert_same(&Value::Int(0), &get("setterCalls"));
}

#[test]
fn testReadInfoIsCachedPerClass() {
    let getter_object =
        ClassDef::new(ClassInfo::new(&anonymous("class", 801)).method(method("getFoo()")))
            .body("getFoo", |_, _| Ok(s("getter")))
            .value(&[]);
    let property_object = ClassDef::new(
        ClassInfo::new(&anonymous("class", 807))
            .property(property("foo", Visibility::Public).default_value(s("property"))),
    )
    .value(&[]);

    let cache = Arc::new(ArrayAdapter::new());
    let new_accessor = || {
        PropertyAccessor::new(
            DISALLOW_MAGIC_METHODS,
            THROW_ON_INVALID_PROPERTY_PATH,
            Some(Arc::clone(&cache) as _),
            None,
            None,
        )
    };
    let check = |accessor: &PropertyAccessor, expected: &str, object: &Value| {
        assert_same(&s(expected), &accessor.get_value(object, p("foo")).unwrap());
    };

    let property_accessor = new_accessor();
    check(&property_accessor, "getter", &getter_object);
    check(&property_accessor, "property", &property_object);
    check(&property_accessor, "getter", &getter_object);

    let property_accessor = new_accessor();
    check(&property_accessor, "property", &property_object);
    check(&property_accessor, "getter", &getter_object);
}

#[test]
fn testNullSafePathOnScalarIsNotReadable() {
    let mut properties = PhpArray::new();
    properties.insert("property", s("Bernhard"));
    let object = StdClass::object(properties);

    assert!(
        !set_up()
            .is_readable(&object, p("property?.lastName"))
            .unwrap()
    );
    expect_error(
        set_up().get_value(&object, p("property?.lastName")),
        &no_such_property(),
    );
}

#[test]
fn testCacheReadAccess() {
    let mut obj = new_test_class("foo");

    let property_accessor = cached_accessor(DISALLOW_MAGIC_METHODS, THROW_ON_INVALID_PROPERTY_PATH);
    assert_same(
        &s("foo"),
        &property_accessor
            .get_value(&obj, p("publicGetSetter"))
            .unwrap(),
    );
    property_accessor
        .set_value(&mut obj, p("publicGetSetter"), s("bar"))
        .unwrap();
    property_accessor
        .set_value(&mut obj, p("publicGetSetter"), s("baz"))
        .unwrap();
    assert_same(
        &s("baz"),
        &property_accessor
            .get_value(&obj, p("publicGetSetter"))
            .unwrap(),
    );
}

/// `createMock(PropertyReadInfoExtractorInterface::class)` that expects
/// one `getReadInfo(\stdClass::class, 'foo')` call and returns null.
#[derive(Debug, Default)]
struct NullReadInfoExtractor {
    calls: Mutex<Vec<(String, String)>>,
}

impl PropertyReadInfoExtractor for NullReadInfoExtractor {
    fn get_read_info(
        &self,
        class: &ClassInfo,
        property: &str,
        _: &Context,
    ) -> Result<Option<PropertyReadInfo>, Exception> {
        self.calls
            .lock()
            .unwrap()
            .push((class.name.clone(), property.to_owned()));
        Ok(None)
    }
}

#[test]
fn testNullReadInfoIsCached() {
    let obj = object(&[("foo", s("bar"))]);

    let extractor = Arc::new(NullReadInfoExtractor::default());

    let property_accessor = PropertyAccessor::new(
        DISALLOW_MAGIC_METHODS,
        THROW_ON_INVALID_PROPERTY_PATH,
        None,
        Some(extractor.clone()),
        None,
    );

    assert_same(
        &s("bar"),
        &property_accessor.get_value(&obj, p("foo")).unwrap(),
    );
    assert_same(
        &s("bar"),
        &property_accessor.get_value(&obj, p("foo")).unwrap(),
    );
    assert_eq!(
        vec![("stdClass".to_owned(), "foo".to_owned())],
        *extractor.calls.lock().unwrap()
    );
}

#[test]
fn testAttributeWithSpecialChars() {
    let obj = object(&[("@foo", s("bar")), ("a/b", s("1")), ("a%2Fb", s("2"))]);

    let property_accessor = cached_accessor(DISALLOW_MAGIC_METHODS, THROW_ON_INVALID_PROPERTY_PATH);
    assert_same(
        &s("bar"),
        &property_accessor.get_value(&obj, p("@foo")).unwrap(),
    );
    assert_same(
        &s("1"),
        &property_accessor.get_value(&obj, p("a/b")).unwrap(),
    );
    assert_same(
        &s("2"),
        &property_accessor.get_value(&obj, p("a%2Fb")).unwrap(),
    );
}

#[test]
fn testThrowTypeErrorWithInterface() {
    let mut object = type_hinted().value(&[]);

    let e = expect_error(
        set_up().set_value(
            &mut object,
            p("countable"),
            s("This is a string, \\Countable expected."),
        ),
        &invalid_argument(),
    );
    assert!(
        e.message
            .contains("Expected argument of type \"Countable\", \"string\" given"),
        "{}",
        e.message
    );
}

fn generate_anonymous_class(value: Value) -> Value {
    let info = ClassInfo::new(&anonymous("class", 822))
        .property(property("foo", Visibility::Private))
        .method(method("__construct(foo)"))
        .method(method("getFoo()"))
        .method(method("setFoo(foo)"));
    ClassDef::new(info)
        .body("__construct", setter("foo"))
        .body("getFoo", getter("foo"))
        .body("setFoo", setter("foo"))
        .value(&[value])
}

#[test]
fn testAnonymousClassRead() {
    let value = s("bar");

    let obj = generate_anonymous_class(value.clone());

    let property_accessor = cached_accessor(DISALLOW_MAGIC_METHODS, THROW_ON_INVALID_PROPERTY_PATH);

    assert_same(
        &value,
        &property_accessor.get_value(&obj, p("foo")).unwrap(),
    );
}

#[test]
fn testAnonymousClassReadThrowExceptionOnInvalidPropertyPath() {
    let obj = generate_anonymous_class(s("bar"));

    expect_error(
        set_up().get_value(&obj, p("invalid_property")),
        &no_such_property(),
    );
}

#[test]
fn testAnonymousClassReadReturnsNullOnInvalidPropertyWithDisabledException() {
    let obj = generate_anonymous_class(s("bar"));

    let property_accessor = PropertyAccess::create_property_accessor_builder()
        .disable_exception_on_invalid_property_path()
        .get_property_accessor();

    assert!(
        property_accessor
            .get_value(&obj, p("invalid_property"))
            .unwrap()
            .is_null()
    );
}

#[test]
fn testAnonymousClassWrite() {
    let value = s("bar");

    let mut obj = generate_anonymous_class(s(""));

    let property_accessor = cached_accessor(DISALLOW_MAGIC_METHODS, THROW_ON_INVALID_PROPERTY_PATH);
    property_accessor
        .set_value(&mut obj, p("foo"), value.clone())
        .unwrap();

    assert_same(
        &value,
        &property_accessor.get_value(&obj, p("foo")).unwrap(),
    );
}

#[test]
fn testThrowTypeErrorInsideSetterCall() {
    let mut object = test_class_type_error_inside_call().value(&[]);

    expect_error(
        set_up().set_value(&mut object, p("property"), s("foo")),
        "TypeError",
    );
}

#[test]
fn testDoNotDiscardReturnTypeError() {
    let mut object = return_typed().value(&[]);

    let date = DateTimeImmutable::object(DateTimeImmutable::now(TimeZone::Utc));
    expect_error(
        set_up().set_value(&mut object, p("foos"), list(&[date])),
        "TypeError",
    );
}

#[test]
fn testDoNotDiscardReturnTypeErrorWhenWriterMethodIsMisconfigured() {
    let mut object = return_typed().value(&[]);

    expect_error(
        set_up().set_value(&mut object, p("name"), s("foo")),
        "TypeError",
    );
}

#[test]
fn testWriteToSingularPropertyWhilePluralOneExists() {
    let mut object = test_singular_and_plural_props().value(&[]);

    let property_accessor = set_up();
    property_accessor.is_writable(&object, p("email")).unwrap(); // cache access info
    property_accessor
        .set_value(&mut object, p("email"), s("test@email.com"))
        .unwrap();

    assert_same(&s("test@email.com"), &call(&object, "getEmail"));
    assert_same(&list(&[]), &call(&object, "getEmails"));
}

#[test]
fn testWriteToPluralPropertyWhileSingularOneExists() {
    let mut object = test_singular_and_plural_props().value(&[]);

    let property_accessor = set_up();
    property_accessor.is_writable(&object, p("emails")).unwrap(); // cache access info
    property_accessor
        .set_value(&mut object, p("emails"), list(&[s("test@email.com")]))
        .unwrap();

    assert_same(&list(&[s("test@email.com")]), &call(&object, "getEmails"));
    assert!(call(&object, "getEmail").is_null());
}

#[test]
fn testAdderAndRemoverArePreferredOverSetter() {
    let mut object = test_plural_adder_remover_and_setter().value(&[]);

    let property_accessor = set_up();
    property_accessor.is_writable(&object, p("emails")).unwrap(); // cache access info
    property_accessor
        .set_value(&mut object, p("emails"), list(&[s("test@email.com")]))
        .unwrap();

    assert_same(&list(&[s("test@email.com")]), &call(&object, "getEmails"));
}

#[test]
fn testAdderAndRemoverArePreferredOverSetterForSameSingularAndPlural() {
    let mut object = test_plural_adder_remover_and_setter_same_singular_and_plural().value(&[]);

    let property_accessor = set_up();
    property_accessor
        .is_writable(&object, p("aircraft"))
        .unwrap(); // cache access info
    property_accessor
        .set_value(&mut object, p("aircraft"), list(&[s("aeroplane")]))
        .unwrap();

    assert_same(&list(&[s("aeroplane")]), &call(&object, "getAircraft"));
}

#[test]
fn testAdderWithoutRemover() {
    let mut object = test_adder_remover_invalid_methods().value(&[]);

    let e = expect_error(
        set_up().set_value(
            &mut object,
            p("foos"),
            list(&[Value::Int(1), Value::Int(2)]),
        ),
        &no_such_property(),
    );
    assert!(
        e.message.contains(&format!(
            "The add method \"addFoo\" in class \"{NS}TestAdderRemoverInvalidMethods\" was found, but the corresponding remove method \"removeFoo\" was not found."
        )),
        "{}",
        e.message
    );
}

#[test]
fn testAdderWithoutRemoverIsReportedWhenTheValueIsNotACollection() {
    let mut object = test_adder_remover_invalid_methods().value(&[]);

    let e = expect_error(
        set_up().set_value(&mut object, p("foos"), s("not a collection")),
        &no_such_property(),
    );
    assert!(
        e.message.contains(&format!(
            "The add method \"addFoo\" in class \"{NS}TestAdderRemoverInvalidMethods\" was found, but the corresponding remove method \"removeFoo\" was not found."
        )),
        "{}",
        e.message
    );
}

#[test]
fn testRemoverWithoutAdder() {
    let mut object = test_adder_remover_invalid_methods().value(&[]);

    let e = expect_error(
        set_up().set_value(
            &mut object,
            p("bars"),
            list(&[Value::Int(1), Value::Int(2)]),
        ),
        &no_such_property(),
    );
    assert!(
        e.message.contains(&format!(
            "The remove method \"removeBar\" in class \"{NS}TestAdderRemoverInvalidMethods\" was found, but the corresponding add method \"addBar\" was not found."
        )),
        "{}",
        e.message
    );
}

#[test]
fn testAdderAndRemoveNeedsTheExactParametersDefined() {
    let mut object = test_adder_remover_invalid_argument_length().value(&[]);

    let e = expect_error(
        set_up().set_value(&mut object, p("foo"), list(&[Value::Int(1), Value::Int(2)])),
        &no_such_property(),
    );
    assert!(
        e.message.contains(&format!(
            "The method \"addFoo\" in class \"{NS}TestAdderRemoverInvalidArgumentLength\" requires 0 arguments, but should accept only 1."
        )),
        "{}",
        e.message
    );
}

#[test]
fn testSetterNeedsTheExactParametersDefined() {
    let mut object = test_adder_remover_invalid_argument_length().value(&[]);

    let e = expect_error(
        set_up().set_value(&mut object, p("bar"), list(&[Value::Int(1), Value::Int(2)])),
        &no_such_property(),
    );
    assert!(
        e.message.contains(&format!(
            "The method \"setBar\" in class \"{NS}TestAdderRemoverInvalidArgumentLength\" requires 2 arguments, but should accept only 1."
        )),
        "{}",
        e.message
    );
}

#[test]
fn testSetterNeedsPublicAccess() {
    let mut object = test_class_set_value().value(&[Value::Int(0)]);

    let e = expect_error(
        set_up().set_value(&mut object, p("foo"), Value::Int(1)),
        &no_such_property(),
    );
    assert!(
        e.message.contains(&format!(
            "The method \"setFoo\" in class \"{NS}TestClassSetValue\" was found but does not have public access."
        )),
        "{}",
        e.message
    );
}

#[test]
fn testGetPublicProperty() {
    let value = s("A");
    let path = "a";
    let object = test_public_property_getter_on_object().value(&[]);

    assert_same(&value, &set_up().get_value(&object, p(path)).unwrap());
}

#[test]
fn testGetPrivateProperty() {
    let object = test_public_property_getter_on_object().value(&[]);

    let e = expect_error(set_up().get_value(&object, p("b")), &no_such_property());
    assert!(
        e.message.contains(&format!(
            "Can't get a way to read the property \"b\" in class \"{NS}TestPublicPropertyGetterOnObject"
        )),
        "{}",
        e.message
    );
}

#[test]
fn testGetDynamicPublicProperty() {
    let value = s("Bar");
    let path = "foo";
    let object = test_public_property_dynamically_created().value(&[s("Bar")]);

    assert_same(&value, &set_up().get_value(&object, p(path)).unwrap());
}

#[test]
fn testGetDynamicPublicPropertyWithMagicGetterDisallow() {
    let object = test_public_property_getter_on_object_magic_get().value(&[]);
    let property_accessor = accessor(DISALLOW_MAGIC_METHODS, THROW_ON_INVALID_PROPERTY_PATH);

    expect_error(
        property_accessor.get_value(&object, p("c")),
        &no_such_property(),
    );
}

#[test]
fn testGetDynamicPublicPropertyWithMagicGetterAllow() {
    let value = s("B");
    let path = "b";
    let object = test_public_property_getter_on_object_magic_get().value(&[]);
    assert_same(&value, &set_up().get_value(&object, p(path)).unwrap());
}

#[test]
fn testSetDynamicPropertyOfClassWithAllowDynamicProperties() {
    let mut object = test_public_property_dynamically_created().value(&[s("Bar")]);

    let property_accessor = set_up();
    assert!(property_accessor.is_writable(&object, p("foo")).unwrap());

    property_accessor
        .set_value(&mut object, p("foo"), s("Baz"))
        .unwrap();

    let Value::Object(o) = &object else {
        unreachable!()
    };
    assert_same(&s("Baz"), &o.property(b"foo").unwrap());
}

#[test]
fn testSetDynamicPropertyOfChildOfClassWithAllowDynamicProperties() {
    let parent = test_public_property_dynamically_created();
    let mut object =
        ClassDef::extending(ClassInfo::new(&anonymous(&parent.info.name, 1083)), &parent)
            .value(&[s("Bar")]);

    let property_accessor = set_up();
    assert!(property_accessor.is_writable(&object, p("foo")).unwrap());

    property_accessor
        .set_value(&mut object, p("foo"), s("Baz"))
        .unwrap();

    let Value::Object(o) = &object else {
        unreachable!()
    };
    assert_same(&s("Baz"), &o.property(b"foo").unwrap());
}

#[test]
fn testPrivatePropertyOfClassWithAllowDynamicPropertiesIsNotWritable() {
    let info = ClassInfo::new(&anonymous("class", 1096))
        .allow_dynamic_properties()
        .property(property("foo", Visibility::Private).default_value(s("Bar")));
    let mut object = ClassDef::new(info).value(&[]);

    let property_accessor = set_up();
    assert!(!property_accessor.is_writable(&object, p("foo")).unwrap());

    expect_error(
        property_accessor.set_value(&mut object, p("foo"), s("Baz")),
        &no_such_property(),
    );
}

#[test]
fn testDynamicPropertyOfClassWithoutAllowDynamicPropertiesIsNotWritable() {
    let mut object = ClassDef::new(ClassInfo::new(&anonymous("class", 1111))).value(&[]);
    let Value::Object(o) = &object else {
        unreachable!()
    };
    o.property_store().unwrap().set("foo", s("Bar"));

    let property_accessor = set_up();
    assert!(!property_accessor.is_writable(&object, p("foo")).unwrap());

    let e = expect_error(
        property_accessor.set_value(&mut object, p("foo"), s("Baz")),
        &no_such_property(),
    );
    assert!(
        e.message
            .contains("Could not determine access type for property \"foo\""),
        "{}",
        e.message
    );
}

#[test]
fn testDynamicPropertyOfChildOfInternalClassIsNotWritable() {
    let exception = ClassInfo::new("Exception")
        .internal()
        .implements("Throwable");
    let info = ClassInfo::new(&anonymous("Exception", 1127)).extends(&exception);
    let mut object = ClassDef::new(info).value(&[]);
    let Value::Object(o) = &object else {
        unreachable!()
    };
    o.property_store().unwrap().set("foo", s("Bar"));

    let property_accessor = set_up();
    assert!(!property_accessor.is_writable(&object, p("foo")).unwrap());

    let e = expect_error(
        property_accessor.set_value(&mut object, p("foo"), s("Baz")),
        &no_such_property(),
    );
    assert!(
        e.message
            .contains("Could not determine access type for property \"foo\""),
        "{}",
        e.message
    );
}

#[test]
fn testPropertyOfIncompleteClassIsNotWritable() {
    let mut object = unserialize(
        br#"O:16:"NotExistingClass":1:{s:3:"foo";s:3:"Bar";}"#,
        &Classes::new(),
        &Registry::empty(),
    )
    .unwrap();

    let property_accessor = set_up();
    assert!(!property_accessor.is_writable(&object, p("foo")).unwrap());

    let e = expect_error(
        property_accessor.set_value(&mut object, p("foo"), s("Baz")),
        &no_such_property(),
    );
    assert_eq!(
        "Could not determine access type for property \"foo\" in class \"__PHP_Incomplete_Class\".",
        e.message
    );
}

#[test]
fn testSetValueCallsMagicSetForNonPublicPropertyOfStdClassSubclass() {
    let info = ClassInfo::new(&anonymous("stdClass", 1171))
        .extends(&std_class_info())
        .property(
            property("calls", Visibility::Public)
                .typed("array")
                .default_value(Value::Array(PhpArray::new())),
        )
        .property(property("foo", Visibility::Protected))
        .method(method("__set(string name, mixed value): void"));
    let mut object = ClassDef::new(info)
        .body("__set", |this, args| {
            this.push("calls", list(args))?;
            Ok(Value::Null)
        })
        .value(&[]);
    let property_accessor = accessor(DISALLOW_MAGIC_METHODS, THROW_ON_INVALID_PROPERTY_PATH);

    assert!(property_accessor.is_writable(&object, p("foo")).unwrap());

    property_accessor
        .set_value(&mut object, p("foo"), s("Baz"))
        .unwrap();

    let Value::Object(o) = &object else {
        unreachable!()
    };
    assert_same(
        &list(&[list(&[s("foo"), s("Baz")])]),
        &o.property_store().unwrap().get("calls").unwrap(),
    );
}

#[test]
fn testSetValueWrongTypeShouldThrowWrappedException() {
    let mut object = test_class_typed_property().value(&[]);

    let e = expect_error(
        set_up().set_value(&mut object, p("publicProperty"), s("string")),
        &invalid_argument(),
    );
    assert!(
        e.message.contains(
            "Expected argument of type \"float\", \"string\" given at property path \"publicProperty\""
        ),
        "{}",
        e.message
    );
}

#[test]
fn testCastDateTime() {
    let mut object = type_hinted().value(&[]);

    set_up()
        .set_value(
            &mut object,
            p("date"),
            DateTime::object(DateTimeImmutable::now(TimeZone::Utc)),
        )
        .unwrap();

    let Value::Object(date) = call(&object, "getDate") else {
        panic!("getDate() returns an object");
    };
    assert!(is_instance(&*date, "DateTimeImmutable"));
}

#[test]
fn testCastDateTimeImmutable() {
    let mut object = type_hinted().value(&[]);

    set_up()
        .set_value(
            &mut object,
            p("date_mutable"),
            DateTimeImmutable::object(DateTimeImmutable::now(TimeZone::Utc)),
        )
        .unwrap();

    let Value::Object(date) = call(&object, "getDate") else {
        panic!("getDate() returns an object");
    };
    assert!(is_instance(&*date, "DateTime"));
}

/// The two tests before this one with the dates that the forms make.
#[rstest]
#[case::date_time(
    "date",
    object::DateTime::object(date::DateTimeImmutable::now()),
    "DateTimeImmutable"
)]
#[case::date_time_immutable(
    "date_mutable",
    Value::new_object(date::DateTimeImmutable::now()),
    "DateTime"
)]
fn a_date_of_a_form_gets_the_class_of_the_property(
    #[case] property: &str,
    #[case] value: Value,
    #[case] class: &str,
) {
    let time = date_of(&value).map(|date| date.format("U.u"));
    let mut object = type_hinted().value(&[]);
    set_up().set_value(&mut object, p(property), value).unwrap();

    let stored = call(&object, "getDate");
    let stored_class = stored.as_object().map(|date| date.class());
    let stored_time = date_of(&stored).map(|date| date.format("U.u"));
    assert_eq!((stored_class, stored_time), (Some(class), time));
}

#[test]
fn testGetValuePropertyThrowsExceptionIfUninitializedWithoutLazyGhost() {
    let e = expect_error(
        set_up().get_value(
            &uninitialized_object_property().value(&[]),
            p("uninitialized"),
        ),
        &uninitialized(),
    );
    assert_eq!(
        "The property \"Symfony\\Component\\PropertyAccess\\Tests\\Fixtures\\UninitializedObjectProperty::$uninitialized\" is not readable because it is typed \"DateTimeInterface\". You should initialize it or declare a default value instead.",
        e.message
    );
}

#[test]
fn testGetValueGetterThrowsExceptionIfUninitializedWithoutLazyGhost() {
    let e = expect_error(
        set_up().get_value(
            &uninitialized_object_property().value(&[]),
            p("privateUninitialized"),
        ),
        &uninitialized(),
    );
    assert_eq!(
        "The property \"Symfony\\Component\\PropertyAccess\\Tests\\Fixtures\\UninitializedObjectProperty::$privateUninitialized\" is not readable because it is typed \"DateTimeInterface\". You should initialize it or declare a default value instead.",
        e.message
    );
}

fn void_accessor_provider() -> [(&'static str, Option<bool>); 5] {
    [
        ("setValue", Some(false)),
        ("setterValue", Some(false)),
        ("neverValue", Some(false)),
        ("normalValue", Some(false)),
        ("undefinedValue", None),
    ]
}

#[test]
fn testIgnoreVoidAccessor() {
    for (property, value) in void_accessor_provider() {
        let object = test_ignore_void_accessor().value(&[]);
        let result = set_up().get_value(&object, p(property));
        match value {
            None => {
                expect_error(result, &no_such_property());
            }
            Some(value) => assert_same(&Value::Bool(value), &result.unwrap()),
        }
    }
}

#[test]
fn testIsWritableWithAsymmetricVisibility() {
    let object = asymmetric_visibility().value(&[]);
    let property_accessor = set_up();

    assert!(
        property_accessor
            .is_writable(&object, p("publicPublic"))
            .unwrap()
    );
    assert!(
        !property_accessor
            .is_writable(&object, p("publicProtected"))
            .unwrap()
    );
    assert!(
        !property_accessor
            .is_writable(&object, p("publicPrivate"))
            .unwrap()
    );
    assert!(
        !property_accessor
            .is_writable(&object, p("privatePrivate"))
            .unwrap()
    );
    assert!(
        !property_accessor
            .is_writable(&object, p("virtualNoSetHook"))
            .unwrap()
    );
    assert!(
        property_accessor
            .is_writable(&object, p("virtualNoGetHook"))
            .unwrap()
    );
}

#[test]
fn testIsReadableWithAsymmetricVisibility() {
    let object = asymmetric_visibility().value(&[]);
    let property_accessor = set_up();

    assert!(
        property_accessor
            .is_readable(&object, p("publicPublic"))
            .unwrap()
    );
    assert!(
        property_accessor
            .is_readable(&object, p("publicProtected"))
            .unwrap()
    );
    assert!(
        property_accessor
            .is_readable(&object, p("publicPrivate"))
            .unwrap()
    );
    assert!(
        !property_accessor
            .is_readable(&object, p("privatePrivate"))
            .unwrap()
    );
    assert!(
        property_accessor
            .is_readable(&object, p("virtualNoSetHook"))
            .unwrap()
    );
    assert!(
        !property_accessor
            .is_readable(&object, p("virtualNoGetHook"))
            .unwrap()
    );
}

fn set_value_with_asymmetric_visibility_data_provider() -> [(&'static str, Option<String>); 6] {
    [
        ("publicPublic", None),
        ("publicProtected", Some(no_such_property())),
        ("publicPrivate", Some(no_such_property())),
        ("privatePrivate", Some(no_such_property())),
        ("virtualNoGetHook", None),
        ("virtualNoSetHook", Some(no_such_property())),
    ]
}

#[test]
fn testSetValueWithAsymmetricVisibility() {
    for (property_path, expected_exception) in set_value_with_asymmetric_visibility_data_provider()
    {
        let mut object = asymmetric_visibility().value(&[]);

        let result = set_up().set_value(&mut object, p(property_path), Value::Bool(true));
        match expected_exception {
            Some(expected_exception) => {
                expect_error(result, &expected_exception);
            }
            None => result.unwrap(),
        }
    }
}

#[test]
fn testCustomPropertyPathImplementation() {
    let mut array = array(&[("foo.bar", array(&[("baz", s("value"))]))]);
    let path = CustomPropertyPath::new(&["foo.bar", "baz"]);
    let property_accessor = set_up();

    assert_same(
        &s("value"),
        &property_accessor
            .get_value(&array, PathArg::Path(&path))
            .unwrap(),
    );
    assert!(
        property_accessor
            .is_readable(&array, PathArg::Path(&path))
            .unwrap()
    );
    assert!(
        property_accessor
            .is_writable(&array, PathArg::Path(&path))
            .unwrap()
    );

    property_accessor
        .set_value(&mut array, PathArg::Path(&path), s("updated"))
        .unwrap();
    assert_same(
        &crate::fixtures::array(&[("foo.bar", crate::fixtures::array(&[("baz", s("updated"))]))]),
        &array,
    );
}

#[test]
fn testCustomPropertyPathOnArrayAccessObject() {
    let mut storage = PhpArray::new();
    storage.insert("foo", s("value"));
    let mut object = Value::new_object(ArrayObject::new(storage));
    let path = CustomPropertyPath::new(&["foo"]);
    let property_accessor = set_up();

    assert_same(
        &s("value"),
        &property_accessor
            .get_value(&object, PathArg::Path(&path))
            .unwrap(),
    );
    assert!(
        property_accessor
            .is_readable(&object, PathArg::Path(&path))
            .unwrap()
    );
    assert!(
        property_accessor
            .is_writable(&object, PathArg::Path(&path))
            .unwrap()
    );

    property_accessor
        .set_value(&mut object, PathArg::Path(&path), s("updated"))
        .unwrap();
    let Value::Object(o) = &object else {
        unreachable!()
    };
    assert_same(
        &array(&[("foo", s("updated"))]),
        &Value::Array(o.downcast_ref::<ArrayObject>().unwrap().storage()),
    );
}

#[test]
fn testCustomPropertyPathDoesNotUseStdClassPropertyWithDot() {
    let mut object = object(&[("foo.bar", s("value"))]);
    let path = CustomPropertyPath::new(&["foo.bar"]);
    let property_accessor = set_up();

    assert!(
        !property_accessor
            .is_readable(&object, PathArg::Path(&path))
            .unwrap()
    );
    assert!(
        !property_accessor
            .is_writable(&object, PathArg::Path(&path))
            .unwrap()
    );

    if let Err(e) = property_accessor.set_value(&mut object, PathArg::Path(&path), s("updated")) {
        assert!(e.is_a(&no_such_index()), "{e}");
    }

    let Value::Object(o) = &object else {
        unreachable!()
    };
    assert_same(&s("value"), &o.property(b"foo.bar").unwrap());

    let e = expect_error(
        property_accessor.get_value(&object, PathArg::Path(&path)),
        &no_such_index(),
    );
    assert_eq!(
        "Cannot read index \"foo.bar\" from object of type \"stdClass\" because it doesn't implement \\ArrayAccess.",
        e.message
    );
}

/// A read or write info extractor that always gives the same info
/// (`createStub(...)->willReturn(...)`).
struct Always<T>(T);

impl PropertyReadInfoExtractor for Always<PropertyReadInfo> {
    fn get_read_info(
        &self,
        _: &ClassInfo,
        _: &str,
        _: &Context,
    ) -> Result<Option<PropertyReadInfo>, symfony_type_info::Exception> {
        Ok(Some(self.0.clone()))
    }
}

impl PropertyWriteInfoExtractor for Always<PropertyWriteInfo> {
    fn get_write_info(
        &self,
        _: &ClassInfo,
        _: &str,
        _: &Context,
    ) -> Result<Option<PropertyWriteInfo>, symfony_type_info::Exception> {
        Ok(Some(self.0.clone()))
    }
}

/// An accessor without magic methods that reads by the property `name`.
fn reading(name: &str, visibility: Visibility, by_ref: bool, throw: i64) -> PropertyAccessor {
    let info = PropertyReadInfo::new(
        ReadType::Property,
        name.to_owned(),
        visibility,
        Binding::Instance,
        by_ref,
    );
    PropertyAccessor::new(
        DISALLOW_MAGIC_METHODS,
        throw,
        None,
        Some(Arc::new(Always(info))),
        None,
    )
}

/// An accessor without magic methods that writes the property `publicSet`.
fn writing_public_set(throw: i64) -> PropertyAccessor {
    let info = PropertyWriteInfo::new(
        WriteType::Property,
        Some("publicSet".to_owned()),
        Some(Visibility::Public),
        Some(Binding::Instance),
    );
    PropertyAccessor::new(
        DISALLOW_MAGIC_METHODS,
        throw,
        None,
        None,
        Some(Arc::new(Always(info))),
    )
}

/// `$object->$name`.
fn property_of(object: &Value, name: &str) -> Value {
    let Value::Object(object) = object else {
        panic!("not an object: {object:?}");
    };
    engine::read_property(object, name).unwrap()
}

/// `get_object_vars($object)`.
fn object_vars(object: &Value) -> PhpArray {
    let Value::Object(object) = object else {
        panic!("not an object: {object:?}");
    };
    object.properties()
}

#[test]
fn testGetValueThrowsExceptionIfUninitializedPropertyOfAnonymousClassIsReadByReference() {
    let info = ClassInfo::new(&anonymous("class", 220))
        .property(property("uninitialized", Visibility::Public).typed("string"))
        .method(method("__construct()"))
        .method(method("__get(name)"));
    let object = ClassDef::new(info)
        .body("__construct", |this, _| {
            let object = this.object();
            object.property_store().unwrap().unset("uninitialized");
            Ok(Value::Null)
        })
        // `return $this->$name` by reference
        .body("__get", |_, _| {
            Err(Thrown::new(
                "Error",
                "Cannot access uninitialized non-nullable property class@anonymous::$uninitialized by reference",
                0,
            ))
        })
        .value(&[]);

    let e = expect_error(
        set_up().get_value(&object, p("uninitialized")),
        &uninitialized(),
    );
    assert_eq!(
        "The property \"class@anonymous::$uninitialized\" is not readable because it is typed \"string\". You should initialize it or declare a default value instead.",
        e.message
    );
}

#[test]
fn testGetValueReadsUntypedNullPropertyOfArrayObjectSubclass() {
    let mut def = traversable_array_object();
    def.info.name = anonymous("ArrayObject", 456);
    def.info = def
        .info
        .implements("ArrayObject")
        .property(property("untypedNull", Visibility::Public));
    let object = def.value(&[array(&[("storage", s("value"))])]);

    let property_accessor = set_up();
    assert!(
        property_accessor
            .is_readable(&object, p("untypedNull"))
            .unwrap()
    );
    assert_same(
        &Value::Null,
        &property_accessor
            .get_value(&object, p("untypedNull"))
            .unwrap(),
    );
}

#[test]
fn testCachePoolIgnoresUndeclaredNames() {
    let info = ClassInfo::new(&anonymous("class", 754))
        .property(property("name", Visibility::Public))
        .property(
            property("values", Visibility::Public).default_value(Value::Array(PhpArray::new())),
        )
        .property(property("fullName", Visibility::Private))
        .method(method("getFullName()"))
        .method(method("setFullName(fullName)"))
        .method(method("__get(name)"))
        .method(method("__set(name, value): void"));
    let values = |this: &This<'_>| match this.get("values") {
        Ok(Value::Array(values)) => values,
        other => panic!("{other:?}"),
    };
    let key = |args: &[Value]| Key::from_value(&args[0]).unwrap();
    let mut object = ClassDef::new(info)
        .body("getFullName", getter("fullName"))
        .body("setFullName", setter("fullName"))
        .body("__get", move |this, args| {
            Ok(values(this).get(&key(args)).cloned().unwrap_or_default())
        })
        .body("__set", move |this, args| {
            let mut values = values(this);
            values.insert(key(args), args[1].clone());
            this.set("values", Value::Array(values));
            Ok(Value::Null)
        })
        .value(&[]);
    let cache = Arc::new(ArrayAdapter::new());
    let property_accessor = PropertyAccessor::new(
        MAGIC_GET | MAGIC_SET,
        DO_NOT_THROW,
        Some(cache.clone()),
        None,
        None,
    );
    // array_keys(array_filter($cache->getValues())), without the items that were only looked for
    let cached_keys = || {
        let values = cache.get_values(false);
        values
            .iter()
            .filter(|(_, value)| !matches!(value, StoredValue::Miss))
            .map(|(key, _)| key.clone())
            .collect::<Vec<_>>()
    };
    let mut set_and_get = |property: &str| {
        property_accessor
            .set_value(&mut object, p(property), s(property))
            .unwrap();
        assert_same(
            &s(property),
            &property_accessor.get_value(&object, p(property)).unwrap(),
        );
    };

    for property in ["name", "fullName", "full_name", "FullName"] {
        set_and_get(property);
    }

    let keys = cached_keys();
    assert_eq!(8, keys.len());

    for property in [
        "FULLNAME",
        "fullname",
        "full__name",
        "_full_name",
        "full_name_",
        "full name",
    ] {
        set_and_get(property);
    }

    set_and_get("magic");
    assert_same(
        &array(&[("magic", s("magic"))]),
        &property_of(&object, "values"),
    );
    assert_same(
        &Value::Null,
        &property_accessor
            .get_value(&crate::fixtures::object(&[]), p("unknown"))
            .unwrap(),
    );
    assert_same(
        &s("value"),
        &property_accessor
            .get_value(&array(&[("key", s("value"))]), p("[key]"))
            .unwrap(),
    );

    assert_eq!(keys, cached_keys());
}

/// An anonymous class whose name holds the path that PHP gives it.
fn expect_int_type_error(info: ClassInfo) {
    let e = expect_error(
        set_up().set_value(&mut ClassDef::new(info).value(&[]), p("foo"), s("bar")),
        &invalid_argument(),
    );
    assert_eq!(
        "Expected argument of type \"int\", \"string\" given at property path \"foo\".",
        e.message
    );
}

/// The name of an anonymous class declared in `eval()`'d code contains
/// spaces.
const EVALD: &str = "class@anonymous\0/app/Tests/PropertyAccessorTest.php(866) : eval()'d code:1$0";

#[test]
fn testThrowTypeErrorOnSetterOfAnonymousClass() {
    let class = anonymous("class", 849);
    expect_int_type_error(ClassInfo::new(&class).method(method("setFoo(int foo): void")));
}

#[test]
fn testThrowTypeErrorOnPropertyOfAnonymousClassWithSpacesInItsName() {
    expect_int_type_error(
        ClassInfo::new(EVALD).property(
            property("foo", Visibility::Public)
                .typed("int")
                .default_value(Value::Int(0)),
        ),
    );
}

#[test]
fn testThrowTypeErrorOnSetterOfAnonymousClassWithSpacesInItsName() {
    expect_int_type_error(ClassInfo::new(EVALD).method(method("setFoo(int foo): void")));
}

#[test]
fn testErrorsAreJoinedWithSinglePeriods() {
    let mut object = test_adder_remover_invalid_argument_length().value(&[]);
    let e = expect_error(
        set_up().set_value(&mut object, p("foo"), list(&[Value::Int(1), Value::Int(2)])),
        &no_such_property(),
    );
    let class = format!("{NS}TestAdderRemoverInvalidArgumentLength");
    assert_eq!(
        format!(
            "The method \"addFoo\" in class \"{class}\" requires 0 arguments, but should accept only 1. The method \"removeFoo\" in class \"{class}\" requires 2 arguments, but should accept only 1."
        ),
        e.message
    );
}

#[test]
fn testGetValueOnWriteOnlyVirtualPropertyThrows() {
    let object = asymmetric_visibility().value(&[]);
    expect_error(
        set_up().get_value(&object, p("virtualNoGetHook")),
        &no_such_property(),
    );
}

#[test]
fn testGetValueOnWriteOnlyVirtualPropertyIgnoresInvalidProperty() {
    let object = asymmetric_visibility().value(&[]);
    let property_accessor = accessor(DISALLOW_MAGIC_METHODS, DO_NOT_THROW);
    assert_same(
        &Value::Null,
        &property_accessor
            .get_value(&object, p("virtualNoGetHook"))
            .unwrap(),
    );
}

#[test]
fn testGetValueOnWriteOnlyVirtualPropertyWithCustomExtractor() {
    let object = asymmetric_visibility().value(&[]);
    let name = "virtualNoGetHook";

    let ignoring_accessor = reading(name, Visibility::Public, true, DO_NOT_THROW);
    assert_same(
        &Value::Null,
        &ignoring_accessor.get_value(&object, p(name)).unwrap(),
    );

    let property_accessor = reading(
        name,
        Visibility::Public,
        true,
        THROW_ON_INVALID_PROPERTY_PATH,
    );
    assert!(!property_accessor.is_readable(&object, p(name)).unwrap());

    expect_error(
        property_accessor.get_value(&object, p(name)),
        &no_such_property(),
    );
}

#[test]
fn testGetValueReadsUntypedVirtualPropertyThatReturnsNull() {
    let object = untyped_virtual_property().value(&[]);
    let property_accessor = set_up();

    assert!(
        property_accessor
            .is_readable(&object, p("virtualNull"))
            .unwrap()
    );
    assert_same(
        &Value::Null,
        &property_accessor
            .get_value(&object, p("virtualNull"))
            .unwrap(),
    );
}

/// Without the two assertions on `withReferenceHook` (see the fixture).
#[test]
fn testSetNestedValueOfArraysThatCannotBeReferenced() {
    let mut object = unreferenceable_arrays().value(&[]);
    let property_accessor = set_up();
    let expected = array(&[
        ("foo", array(&[("bar", Value::Int(2))])),
        ("baz", Value::Int(3)),
    ]);

    for (path, value) in [
        ("withSetter[foo][bar]", 2),
        ("withSetter[baz]", 3),
        ("withSetHook[foo][bar]", 2),
        ("withSetHook[BAZ]", 3),
    ] {
        property_accessor
            .set_value(&mut object, p(path), Value::Int(value))
            .unwrap();
    }
    assert_same(&expected, &property_of(&object, "withSetter"));
    assert_same(&expected, &property_of(&object, "withSetHook"));

    assert!(
        !property_accessor
            .is_writable(&object, p("notWritable[foo][bar]"))
            .unwrap()
    );
    expect_error(
        property_accessor.set_value(&mut object, p("notWritable[foo][bar]"), Value::Int(2)),
        &no_such_property(),
    );
}

#[test]
fn testGetValueOnStaticPropertyThrows() {
    let object = test_class_static_property().value(&[]);
    let parent = crate::fixtures::object(&[("child", object.clone())]);
    let property_accessor = set_up();

    assert!(
        !property_accessor
            .is_readable(&object, p("staticProperty"))
            .unwrap()
    );
    assert!(
        !property_accessor
            .is_readable(&parent, p("child.staticProperty"))
            .unwrap()
    );

    let e = expect_error(
        property_accessor.get_value(&object, p("staticProperty")),
        &no_such_property(),
    );
    assert_eq!(
        format!(
            "The property \"staticProperty\" in class \"{NS}TestClassStaticProperty\" is static."
        ),
        e.message
    );
}

#[test]
fn testSetValueOnStaticPropertyThrows() {
    let mut object = test_class_static_property().value(&[]);
    let property_accessor = set_up();

    assert!(
        !property_accessor
            .is_writable(&object, p("staticProperty"))
            .unwrap()
    );

    let e = expect_error(
        property_accessor.set_value(&mut object, p("staticProperty"), s("instance")),
        &no_such_property(),
    );
    assert_eq!(
        format!(
            "The property \"staticProperty\" in class \"{NS}TestClassStaticProperty\" is static."
        ),
        e.message
    );

    assert_eq!(PhpArray::new(), object_vars(&object));
}

#[test]
fn testSetValueIgnoresStaticPropertyIfExceptionIsDisabled() {
    let property_accessor = PropertyAccess::create_property_accessor_builder()
        .disable_exception_on_invalid_property_path()
        .get_property_accessor();
    let mut object = test_class_static_property().value(&[]);

    property_accessor
        .set_value(&mut object, p("staticProperty"), s("instance"))
        .unwrap();

    assert_eq!(PhpArray::new(), object_vars(&object));
}

#[rstest]
#[case("from-getter", test_class_static_property_with_accessors())]
#[case("from-magic", test_class_static_property_with_magic_methods())]
fn testStaticPropertyIsAccessedThroughItsAccessorsOrMagicMethods(
    #[case] read: &str,
    #[case] class: ClassDef,
) {
    let mut object = class.value(&[]);
    let property_accessor = set_up();

    assert_same(
        &s(read),
        &property_accessor
            .get_value(&object, p("staticProperty"))
            .unwrap(),
    );
    property_accessor
        .set_value(&mut object, p("staticProperty"), s("instance"))
        .unwrap();
    assert_same(&list(&[s("instance")]), &property_of(&object, "written"));
}

#[test]
fn testStaticPropertyIsNotAccessedThroughDisabledMagicMethods() {
    let property_accessor = accessor(0, THROW_ON_INVALID_PROPERTY_PATH);
    let mut object = test_class_static_property_with_magic_methods().value(&[]);

    assert!(
        !property_accessor
            .is_readable(&object, p("staticProperty"))
            .unwrap()
    );
    assert!(
        !property_accessor
            .is_writable(&object, p("staticProperty"))
            .unwrap()
    );

    let e = expect_error(
        property_accessor.set_value(&mut object, p("staticProperty"), s("instance")),
        &no_such_property(),
    );
    assert_eq!(
        format!(
            "The property \"staticProperty\" in class \"{NS}TestClassStaticPropertyWithMagicMethods\" is static."
        ),
        e.message
    );

    assert_same(&list(&[]), &property_of(&object, "written"));
}

#[test]
fn testUntypedStaticPropertyIsReadThroughMagicGet() {
    let info = ClassInfo::new(&anonymous("class", 1530))
        .property(
            property("staticProperty", Visibility::Public)
                .kind(PropertyKind::Static)
                .default_value(s("static")),
        )
        .method(method("__get(string name): mixed"));
    let object = ClassDef::new(info)
        .body("__get", |_, _| Ok(s("from-magic")))
        .value(&[]);
    let property_accessor = set_up();

    assert!(
        property_accessor
            .is_readable(&object, p("staticProperty"))
            .unwrap()
    );
    assert_same(
        &s("from-magic"),
        &property_accessor
            .get_value(&object, p("staticProperty"))
            .unwrap(),
    );
}

#[test]
fn testStaticPropertyOfArrayObjectWithArrayAsPropsIsAccessedAsArrayKey() {
    let mut entries = PhpArray::new();
    entries.insert("staticProperty", s("array"));
    let array_object = test_class_static_property_array_object(entries);
    let mut object = Value::Object(array_object.clone());
    let property_accessor = set_up();

    assert!(
        property_accessor
            .is_readable(&object, p("staticProperty"))
            .unwrap()
    );
    assert!(
        property_accessor
            .is_writable(&object, p("staticProperty"))
            .unwrap()
    );
    assert_same(
        &s("array"),
        &property_accessor
            .get_value(&object, p("staticProperty"))
            .unwrap(),
    );

    property_accessor
        .set_value(&mut object, p("staticProperty"), s("instance"))
        .unwrap();

    assert_same(
        &array(&[("staticProperty", s("instance"))]),
        &Value::Array(array_object_contents(&array_object)),
    );
}

#[test]
fn testGetValueOnPropertyThatIsNotPubliclyReadableThrows() {
    let object = new_test_class("Bernhard");
    let property_accessor = reading(
        "privateProperty",
        Visibility::Private,
        false,
        THROW_ON_INVALID_PROPERTY_PATH,
    );

    assert!(
        !property_accessor
            .is_readable(&object, p("privateProperty"))
            .unwrap()
    );

    let e = expect_error(
        property_accessor.get_value(&object, p("privateProperty")),
        &no_such_property(),
    );
    assert_eq!(
        format!(
            "The property \"privateProperty\" in class \"{NS}TestClass\" is not publicly readable."
        ),
        e.message
    );
}

#[test]
fn testSetValueWithAsymmetricVisibilityIgnoresInvalidProperty() {
    let mut object = asymmetric_visibility().value(&[]);

    accessor(DISALLOW_MAGIC_METHODS, DO_NOT_THROW)
        .set_value(&mut object, p("publicPrivate"), Value::Bool(true))
        .unwrap();

    assert_same(&Value::Null, &property_of(&object, "publicPrivate"));
}

#[test]
fn testReadonlyPropertyIsWritableUntilInitialized() {
    let mut object = readonly_public_set().value(&[]);
    let property_accessor = writing_public_set(THROW_ON_INVALID_PROPERTY_PATH);

    assert!(
        property_accessor
            .is_writable(&object, p("publicSet"))
            .unwrap()
    );

    property_accessor
        .set_value(&mut object, p("publicSet"), Value::Null)
        .unwrap();

    assert_same(&Value::Null, &property_of(&object, "publicSet"));
    assert!(
        !property_accessor
            .is_writable(&object, p("publicSet"))
            .unwrap()
    );

    let e = expect_error(
        property_accessor.set_value(&mut object, p("publicSet"), s("value")),
        &no_such_property(),
    );
    assert_eq!(
        format!(
            "The property \"publicSet\" in class \"{NS}ReadonlyPublicSet\" is readonly and already initialized."
        ),
        e.message
    );
}

#[test]
fn testSetValueOnInitializedReadonlyPropertyIgnoresInvalidProperty() {
    let mut object = readonly_public_set().value(&[]);
    let property_accessor = writing_public_set(DO_NOT_THROW);

    // `$object->publicSet = 'value'`
    property_accessor
        .set_value(&mut object, p("publicSet"), s("value"))
        .unwrap();
    property_accessor
        .set_value(&mut object, p("publicSet"), s("other"))
        .unwrap();

    assert_same(&s("value"), &property_of(&object, "publicSet"));
}
