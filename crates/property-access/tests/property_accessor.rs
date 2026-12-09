//! PropertyAccessorTest.php at symfony/property-access. Names and
//! assertions are PHPUnit's; data providers are functions called afresh
//! by each test (PHPUnit builds new objects per data set). Anonymous
//! classes are [`ClassDef`]s named as PHP names them
//! (`class@anonymous\0file:line$n`).
//!
//! Upstream: symfony/property-access Tests/PropertyAccessorTest.php

use std::sync::{Arc, Mutex};

use php_value::constants::Registry;
use php_value::datetime::{DateTime, DateTimeImmutable, TimeZone};
use php_value::object::{ArrayIterator, ArrayObject, StdClass, is_instance};
use php_value::reflection::{ClassInfo, Visibility};
use php_value::serialize::{Classes, unserialize};
use php_value::{PhpArray, PhpObject, Thrown, Value};
use symfony_cache::ArrayAdapter;
use symfony_property_access::exception::Class;
use symfony_property_access::property_accessor::{
    DISALLOW_MAGIC_METHODS, DO_NOT_THROW, MAGIC_CALL, MAGIC_GET, MAGIC_SET, THROW_ON_INVALID_INDEX,
    THROW_ON_INVALID_PROPERTY_PATH,
};
use symfony_property_access::{
    Error, PathArg, PropertyAccess, PropertyAccessor, PropertyAccessorInterface,
};
use symfony_property_info::{Context, PropertyReadInfo, PropertyReadInfoExtractor};

use crate::fixtures::{
    ClassDef, CustomPropertyPath, NS, array, asymmetric_visibility,
    extended_uninitialized_property, getter, list, method, new_test_class, object, property,
    return_typed, s, setter, test_adder_remover_invalid_argument_length,
    test_adder_remover_invalid_methods, test_class_is_writable, test_class_magic_call,
    test_class_magic_get, test_class_set_value, test_class_type_error_inside_call,
    test_class_typed_property, test_ignore_void_accessor, test_plural_adder_remover_and_setter,
    test_plural_adder_remover_and_setter_same_singular_and_plural,
    test_public_property_dynamically_created, test_public_property_getter_on_object,
    test_public_property_getter_on_object_magic_get, test_singular_and_plural_props,
    ticket5775_object, type_hinted, uninitialized_object_property, uninitialized_private_property,
    uninitialized_property,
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
    let value = php_value::reflection::engine::call(o, "__get", &[s("magicProperty")]).unwrap();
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
    let value = php_value::reflection::engine::call(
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
    php_value::reflection::engine::call(o, method, &[]).unwrap()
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
            php_value::compare::loose_equals(&value, &read),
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
    ) -> Option<PropertyReadInfo> {
        self.calls
            .lock()
            .unwrap()
            .push((class.name.clone(), property.to_owned()));
        None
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
}

fn set_value_with_asymmetric_visibility_data_provider() -> [(&'static str, Option<String>); 5] {
    [
        ("publicPublic", None),
        ("publicProtected", Some("Error".to_owned())),
        ("publicPrivate", Some("Error".to_owned())),
        ("privatePrivate", Some(no_such_property())),
        ("virtualNoSetHook", Some("Error".to_owned())),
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
