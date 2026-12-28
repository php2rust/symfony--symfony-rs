//! Port of Symfony\Component\VarExporter\Tests\VarExporterTest.php.
//!
//! `testExport` exports each value of `provideExport()` and compares the
//! code with upstream's fixture file (`Tests/Fixtures/<case>.php`), then
//! reads the code back (`include`) and exports the copy again. The fixture
//! classes are [`UserClass`]es; the subclasses of `ArrayObject` and
//! `ArrayIterator` are [`ArrayLike`] objects around php-value's. The cases
//! on PHP references (`hard-references`, `hard-references-recursive`,
//! `external-references`) and on closures over named callables
//! (`named-closure-method`, `named-closure-static`) are left out, as the
//! `DeepCloneTest` tests on them (n/a): php-value has neither. `private-fcc`
//! runs only on PHP 8.5, and the oracle is PHP 8.4. In the `datetime`
//! case the interval is built with the fields that `$start->diff()` gives
//! (`d` and `days` 7): php-date's `diff()` refuses a date in an identifier
//! zone such as `Europe/Paris`.
//!
//! `testFailingSerialization` leaves out its array that holds a reference
//! to itself, and the dump checks of its values.
//!
//! Upstream: symfony/var-exporter Tests/VarExporterTest.php

use std::sync::{Arc, LazyLock, Once, PoisonError, RwLock};

use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::date::{
    DateDiff, DatePeriod, DateTimeImmutable, DateTimeZone, PeriodEnd,
};
use php2rs_compatibility_tools::value::bcmath::BcNumber;
use php2rs_compatibility_tools::value::constants::Registry as Constants;
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::hash_context::HashContext;
use php2rs_compatibility_tools::value::object::{
    ArrayIterator, ArrayObject, Closure, GenericObject, StdClass,
};
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer, serialize, unserialize};
use php2rs_compatibility_tools::value::spl::SplObjectStorage;
use php2rs_compatibility_tools::value::stream::fopen;
use php2rs_compatibility_tools::value::value::{Object, Thrown, new_object};
use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpObject, PhpString, Value, error_handler, php_array,
};
use php2rs_rustfony_var_exporter::deep_clone::{self, MutableClass, State};
use php2rs_rustfony_var_exporter::internal::Registry;
use php2rs_rustfony_var_exporter::php_file::include_exported;
use php2rs_rustfony_var_exporter::throwable::Throwable;
use php2rs_rustfony_var_exporter::{Error, Exception, VarExporter};
use rstest::rstest;

use crate::deep_clone_test::{FOO_READONLY, GOOD_NIGHT, MY_WAKEUP, fixture, tests};
use crate::user_class::{UserClass, UserObject, Visibility};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Where upstream's fixtures are.
const FIXTURES_DIR: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/var-exporter/Tests/Fixtures"
);

/// `__FILE__` of the test, which the `error` cases' exceptions hold.
const TEST_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/var-exporter/Tests/VarExporterTest.php"
);

/// `class MyPrivateValue`.
static MY_PRIVATE_VALUE: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    Arc::new(
        UserClass::new(&tests("MyPrivateValue"))
            .property("prot", Visibility::Protected, false, Some(Value::Null))
            .property("priv", Visibility::Private, false, Some(Value::Null)),
    )
});

/// `class MyPrivateChildValue extends MyPrivateValue`.
static MY_PRIVATE_CHILD_VALUE: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    Arc::new(UserClass::new(&tests("MyPrivateChildValue")).extends(&MY_PRIVATE_VALUE))
});

/// `abstract class AbstractClass`.
static ABSTRACT_CLASS: LazyLock<UserClass> = LazyLock::new(|| {
    UserClass::new(&tests("AbstractClass"))
        .property("foo", Visibility::Protected, false, Some(Value::Null))
        .property("bar", Visibility::Private, false, Some(Value::Null))
});

/// `class ConcreteClass extends AbstractClass`.
static CONCRETE_CLASS: LazyLock<Arc<UserClass>> =
    LazyLock::new(|| Arc::new(UserClass::new(&tests("ConcreteClass")).extends(&ABSTRACT_CLASS)));

/// `class PrivateConstructor`.
static PRIVATE_CONSTRUCTOR: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    Arc::new(UserClass::new(&tests("PrivateConstructor")).public("prop", Value::Null))
});

/// `class ParentOf__SerializeButNo__Unserialize`.
static PARENT_OF_SERIALIZE_BUT_NO_UNSERIALIZE: LazyLock<UserClass> = LazyLock::new(|| {
    UserClass::new(&tests("ParentOf__SerializeButNo__Unserialize")).property(
        "foo",
        Visibility::Private,
        false,
        Some(Value::from("foo")),
    )
});

/// `class __SerializeButNo__Unserialize`.
static SERIALIZE_BUT_NO_UNSERIALIZE: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    let parent = PARENT_OF_SERIALIZE_BUT_NO_UNSERIALIZE.name.clone();
    let mut class = UserClass::new(&tests("__SerializeButNo__Unserialize"))
        .extends(&PARENT_OF_SERIALIZE_BUT_NO_UNSERIALIZE)
        .public("baz", Value::Null)
        .property("bar", Visibility::Private, false, Some(Value::Null));
    class.serialize = Some(Arc::new(move |object: &UserObject| {
        php_array![
            // $this->getFoo()
            "foo" => object.get_in(&parent, "foo").unwrap_or_default(),
            "baz" => object.get("baz").unwrap_or_default(),
            "bar" => object.get("bar").unwrap_or_default(),
        ]
    }));
    Arc::new(class)
});

/// `class __UnserializeButNo__Serialize`.
static UNSERIALIZE_BUT_NO_SERIALIZE: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    let mut class =
        UserClass::new(&tests("__UnserializeButNo__Serialize")).public("foo", Value::Null);
    class.unserialize = Some(Arc::new(|object: &UserObject, data: &PhpArray| {
        object.set(
            "foo",
            data.get(&Key::from("foo")).cloned().unwrap_or_default(),
        );
    }));
    Arc::new(class)
});

/// `final class FinalStdClass extends \stdClass`.
static FINAL_STD_CLASS: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    let mut class = UserClass::new(&tests("FinalStdClass"));
    class.parents.push("stdClass".to_owned());
    Arc::new(class)
});

/// `class MyCloneable` and `class MyNotCloneable`: their `__clone()` is
/// never called.
static MY_CLONEABLE: LazyLock<Arc<UserClass>> =
    LazyLock::new(|| Arc::new(UserClass::new(&tests("MyCloneable"))));
static MY_NOT_CLONEABLE: LazyLock<Arc<UserClass>> =
    LazyLock::new(|| Arc::new(UserClass::new(&tests("MyNotCloneable"))));

/// `Tests/Fixtures/BackedProperty.php`.
static BACKED_PROPERTY: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    Arc::new(UserClass::new(&fixture("BackedProperty")).public_private_set("name"))
});

/// `Tests/Fixtures/Php74Serializable.php`: `\Serializable`, with
/// `__serialize()` and `__unserialize()`, which win.
static PHP74_SERIALIZABLE: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    let mut class = UserClass::new(&fixture("Php74Serializable")).public("foo", Value::Null);
    class.serialize = Some(Arc::new(|object: &UserObject| {
        let std_object = StdClass::object(PhpArray::new());
        object.set("foo", std_object.clone());
        PhpArray::list([std_object])
    }));
    class.unserialize = Some(Arc::new(|object: &UserObject, data: &PhpArray| {
        object.set("foo", data.get(&Key::Int(0)).cloned().unwrap_or_default());
    }));
    Arc::new(class)
});

/// `Tests/Fixtures/MySerializable.php`.
static MY_SERIALIZABLE: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    let mut class = UserClass::new(&fixture("MySerializable"));
    class.serializable = Some((
        Arc::new(|_: &UserObject| PhpString::from("123")),
        Arc::new(|_: &UserObject, _: &[u8]| {}),
    ));
    Arc::new(class)
});

/// `Tests/Fixtures/FooSerializable.php`.
static FOO_SERIALIZABLE: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    let mut class = UserClass::new(&fixture("FooSerializable")).property(
        "foo",
        Visibility::Private,
        false,
        Some(Value::Null),
    );
    class.serializable = Some((
        Arc::new(|object: &UserObject| {
            serialize(&Value::Array(PhpArray::list([object
                .get("foo")
                .unwrap_or_default()])))
        }),
        Arc::new(|object: &UserObject, data: &[u8]| {
            // [$this->foo] = unserialize($str);
            if let Some(Value::Array(array)) =
                unserialize(data, &Classes::new(), &Constants::empty())
            {
                object.set("foo", array.get(&Key::Int(0)).cloned().unwrap_or_default());
            }
        }),
    ));
    Arc::new(class)
});

/// `Tests/Fixtures/SleepUninitialized.php`: `SleepUninitializedBase`
/// lists two typed properties in `__sleep()`; one stays uninitialized.
static SLEEP_UNINITIALIZED: LazyLock<Arc<UserClass>> = LazyLock::new(|| {
    let mut base = UserClass::new(&fixture("SleepUninitializedBase"))
        .property("set", Visibility::Public, false, None)
        .property("unsetOnParent", Visibility::Public, false, None);
    base.sleep = Some(Arc::new(|_| {
        vec!["set".to_owned(), "unsetOnParent".to_owned()]
    }));
    let mut class = UserClass::new(&fixture("SleepUninitialized")).extends(&base);
    class.sleep.clone_from(&base.sleep);
    Arc::new(class)
});

/// `\Symfony\...\Tests\FinalError` (`final class FinalError extends
/// \Error`).
fn final_error() -> String {
    tests("FinalError")
}

fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for class in [
            &*MY_WAKEUP,
            &*GOOD_NIGHT,
            &*FOO_READONLY,
            &*MY_PRIVATE_VALUE,
            &*MY_PRIVATE_CHILD_VALUE,
            &*CONCRETE_CLASS,
            &*PRIVATE_CONSTRUCTOR,
            &*SERIALIZE_BUT_NO_UNSERIALIZE,
            &*UNSERIALIZE_BUT_NO_SERIALIZE,
            &*FINAL_STD_CLASS,
            &*MY_CLONEABLE,
            &*MY_NOT_CLONEABLE,
            &*BACKED_PROPERTY,
            &*PHP74_SERIALIZABLE,
            &*MY_SERIALIZABLE,
            &*FOO_SERIALIZABLE,
            &*SLEEP_UNINITIALIZED,
        ] {
            class.register();
        }
        if let Some(hooks) = Throwable::hooks(&final_error(), &["Error"]) {
            deep_clone::register_mutable_class(&final_error(), hooks);
        }
        for subclass in ARRAY_SUBCLASSES {
            subclass.register();
        }
    });
}

/// `new $class()` with these properties set, as its constructor sets
/// them (`scope`: the class whose code sets each one).
fn new(class: &Arc<UserClass>, properties: &[(&str, &str, Value)]) -> UserObject {
    register();
    let object = class.instantiate();
    for (scope, name, value) in properties {
        object.write(scope, name, value.clone());
    }
    object
}

fn object(object: UserObject) -> Value {
    Value::Object(new_object(object))
}

/// A subclass of `ArrayObject` or `ArrayIterator` that the tests declare:
/// php-value's object (its flags and storage), the subclass's properties
/// (`__serialize()`'s members, mangled), and whether its `setFlags()`
/// throws (`MyArrayObject`).
#[derive(Debug)]
struct ArrayLike {
    class: &'static Subclass,
    inner: Object,
    members: RwLock<PhpArray>,
}

/// The class a [`Subclass`] extends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Base {
    ArrayObject,
    ArrayIterator,
}

/// A subclass of `ArrayObject` or `ArrayIterator`.
#[derive(Debug)]
struct Subclass {
    name: &'static str,
    base: Base,
    /// The declared properties with their default values, mangled.
    defaults: fn() -> PhpArray,
    forbids_set_flags: bool,
}

const TESTS_NAMESPACE: &str = "Symfony\\Component\\VarExporter\\Tests\\";

/// `#[\AllowDynamicProperties] class ArrayObject extends \ArrayObject`,
/// `class MyArrayObject extends \ArrayObject` and `final class
/// FinalArrayIterator extends \ArrayIterator` (whose `serialize()` and
/// `unserialize()` are not used: `__serialize()` wins).
static ARRAY_SUBCLASSES: &[Subclass] = &[
    Subclass {
        name: "Symfony\\Component\\VarExporter\\Tests\\ArrayObject",
        base: Base::ArrayObject,
        defaults: PhpArray::new,
        forbids_set_flags: false,
    },
    Subclass {
        name: "Symfony\\Component\\VarExporter\\Tests\\MyArrayObject",
        base: Base::ArrayObject,
        defaults: || php_array!["\0Symfony\\Component\\VarExporter\\Tests\\MyArrayObject\0unused" => 123],
        forbids_set_flags: true,
    },
    Subclass {
        name: "Symfony\\Component\\VarExporter\\Tests\\FinalArrayIterator",
        base: Base::ArrayIterator,
        defaults: PhpArray::new,
        forbids_set_flags: false,
    },
];

impl Subclass {
    fn named(name: &str) -> &'static Self {
        let name = format!("{TESTS_NAMESPACE}{name}");
        ARRAY_SUBCLASSES
            .iter()
            .find(|s| s.name == name)
            .unwrap_or(&ARRAY_SUBCLASSES[0])
    }

    /// `newInstanceWithoutConstructor()`, then `parent::__construct($array,
    /// $flags)` when the constructor runs.
    fn instantiate(&'static self, array: PhpArray, flags: i64) -> ArrayLike {
        let inner = match self.base {
            Base::ArrayIterator => new_object(ArrayIterator::with_flags(array, flags)),
            Base::ArrayObject => new_object(ArrayObject::with_flags(array, flags)),
        };
        ArrayLike {
            class: self,
            inner,
            members: RwLock::new((self.defaults)()),
        }
    }

    fn register(&'static self) {
        deep_clone::register_mutable_class(
            self.name,
            MutableClass {
                describe: Arc::new(|object: &Object| {
                    let object = object.downcast_ref::<ArrayLike>()?;
                    Some(State::Unserialize(object.serialize()))
                }),
                instantiate: Arc::new(move || Ok(new_object(self.instantiate(PhpArray::new(), 0)))),
                hydrate: Arc::new(|object: &Object, _: &str, _: &Key, _: Value| {
                    Err(Error(format!(
                        "Cannot create dynamic property {}::$",
                        object.class()
                    )))
                }),
                wakeup: None,
                // ArrayObject::__unserialize(), which sets the flags
                // without calling setFlags()
                unserialize: Some(Arc::new(|object: &Object, data: PhpArray| {
                    let object = object
                        .downcast_ref::<ArrayLike>()
                        .ok_or_else(|| Error("not an array-like object".to_owned()))?;
                    object.unserialize(&data)
                })),
            },
        );
    }
}

impl ArrayLike {
    /// `__serialize()`: `[flags, storage, members, iterator class]`.
    fn serialize(&self) -> PhpArray {
        let mut data = match self.inner.call_method("__serialize", &[]) {
            Some(Ok(Value::Array(data))) => data,
            _ => PhpArray::new(),
        };
        data.insert(
            2,
            Value::Array(
                self.members
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone(),
            ),
        );
        data
    }

    fn unserialize(&self, data: &PhpArray) -> Result<(), Error> {
        let failed = |e: Thrown| Error(e.message.to_string_lossy().into_owned());
        if let Some(flags) = data.get(&Key::Int(0))
            && let Some(result) = self
                .inner
                .call_method("setFlags", std::slice::from_ref(flags))
        {
            result.map_err(failed)?;
        }
        if let Some(Value::Array(storage)) = data.get(&Key::Int(1)) {
            for (key, value) in storage.iter() {
                if let Some(result) = self.inner.offset_set(Some(&key.to_value()), value.clone()) {
                    result.map_err(failed)?;
                }
            }
        }
        if let Some(Value::Array(members)) = data.get(&Key::Int(2)) {
            let mut own = self.members.write().unwrap_or_else(PoisonError::into_inner);
            for (key, value) in members.iter() {
                own.insert(key.clone(), value.clone());
            }
        }
        Ok(())
    }

    /// `$object->name = $value` from outside the class: a dynamic
    /// property.
    fn set(&self, name: &str, value: Value) {
        self.members
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name, value);
    }
}

impl PhpObject for ArrayLike {
    fn class(&self) -> &str {
        self.class.name
    }

    fn properties(&self) -> PhpArray {
        self.members
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.inner.class().eq_ignore_ascii_case(class) || self.inner.instance_of(class)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("setFlags") && self.class.forbids_set_flags {
            return Some(Err(Thrown::new(
                "BadMethodCallException",
                "Calling MyArrayObject::setFlags() is forbidden",
                0,
            )));
        }
        if name.eq_ignore_ascii_case("__serialize") {
            return Some(Ok(Value::Array(self.serialize())));
        }
        self.inner.call_method(name, arguments)
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        self.inner.offset_get(offset)
    }

    fn offset_set(&self, offset: Option<&Value>, value: Value) -> Option<Result<(), Thrown>> {
        self.inner.offset_set(offset, value)
    }
}

/// `new \Error()` (or `new FinalError(false)`) made in the test file,
/// with its `trace` and `line` set by reflection.
fn error(class: &str, trace: PhpArray, line: i64) -> Value {
    let error = if class == "Error" {
        Throwable::of(class)
    } else {
        Throwable::without_constructor(class, &["Error"])
    };
    let Some(error) = error else {
        return Value::Null;
    };
    error.set("file", Value::from(TEST_FILE));
    error.set("trace", Value::Array(trace));
    error.set("line", Value::Int(line));
    Value::Object(new_object(error))
}

/// `provideExport()`'s value for `name`, and whether it is static.
fn case(name: &str) -> Option<(Value, bool)> {
    register();
    scalar_or_internal_case(name)
        .or_else(|| date_case(name))
        .or_else(|| user_case(name))
}

/// The cases of PHP's date classes, alone and in an array object.
fn date_case(name: &str) -> Option<(Value, bool)> {
    Some(match name {
        "datetime" => {
            let paris = DateTimeZone::new("Europe/Paris").ok()?;
            let epoch = DateTimeImmutable::new("@0", None).ok()?;
            let start = DateTimeImmutable::new("2009-10-11", Some(&paris)).ok()?;
            // $start->diff(new \DateTimeImmutable('2009-10-18', $tz))
            let interval = Value::new_object(DateDiff {
                interval: DateInterval {
                    d: 7,
                    ..DateInterval::default()
                },
                days: 7,
            });
            let start = Value::new_object(start);
            let period =
                DatePeriod::from_values(&start, &interval, &PeriodEnd::Recurrences(4), 0)?.ok()?;
            (
                Value::Array(PhpArray::list([
                    DateTime::object(epoch.clone()),
                    Value::new_object(epoch),
                    Value::new_object(paris),
                    interval,
                    Value::new_object(period),
                ])),
                false,
            )
        }
        // new \DatePeriod($start, new \DateInterval('P1D'), 4)
        "date-period" => {
            let paris = DateTimeZone::new("Europe/Paris").ok()?;
            let start = DateTimeImmutable::new("2009-10-11", Some(&paris)).ok()?;
            let day = Value::new_object(DateInterval {
                d: 1,
                ..DateInterval::default()
            });
            let period = DatePeriod::from_values(
                &Value::new_object(start),
                &day,
                &PeriodEnd::Recurrences(4),
                0,
            )?
            .ok()?;
            (Value::new_object(period), false)
        }
        // new \ArrayObject([new \stdClass(), new \DateTimeImmutable('2009-10-11', $tz)])
        "array-object-with-date" => {
            let paris = DateTimeZone::new("Europe/Paris").ok()?;
            let date = DateTimeImmutable::new("2009-10-11", Some(&paris)).ok()?;
            let values =
                PhpArray::list([StdClass::object(PhpArray::new()), Value::new_object(date)]);
            (Value::Object(new_object(ArrayObject::new(values))), false)
        }
        _ => return None,
    })
}

/// The cases of scalars, arrays and PHP's own classes (and their
/// subclasses), and of `\Serializable` objects.
fn scalar_or_internal_case(name: &str) -> Option<(Value, bool)> {
    Some(match name {
        "multiline-string" => (Value::Array(php_array!["\0\0\r\nA" => "B\rC\n\n"]), true),
        "lf-ending-string" => (Value::from("'BOOM'\n.var_dump(123)//'"), true),
        "bool" => (Value::Bool(true), true),
        "simple-array" => (Value::Array(php_array![123, php_array!["abc"]]), true),
        "partially-indexed-array" => (
            Value::Array(php_array![5 => true, 1 => true, 2 => true, 6 => true]),
            true,
        ),
        "negative-keys" => (
            Value::Array(PhpArray::list(
                [
                    php_array![-3 => true, 0 => true, 1 => true],
                    php_array![-3 => true, -2 => true, "a" => true, 0 => true],
                    php_array![-3 => true, -1 => true, 0 => true],
                    php_array![-1 => true, -4 => true, 0 => true, 1 => true],
                ]
                .map(Value::Array),
            )),
            true,
        ),
        "array-object" => {
            // $value = new ArrayObject(); $value[0] = 1;
            // $value->foo = new \ArrayObject(); $value[1] = $value;
            let value = new_object(Subclass::named("ArrayObject").instantiate(PhpArray::new(), 0));
            value.offset_set(Some(&Value::Int(0)), Value::Int(1));
            if let Some(object) = value.downcast_ref::<ArrayLike>() {
                object.set("foo", Value::new_object(ArrayObject::new(PhpArray::new())));
            }
            value.offset_set(Some(&Value::Int(1)), Value::Object(value.clone()));
            (Value::Object(value), false)
        }
        "array-iterator" => (
            Value::new_object(ArrayIterator::with_flags(php_array![123], 1)),
            false,
        ),
        "array-object-custom" => (
            Value::new_object(Subclass::named("MyArrayObject").instantiate(php_array![234], 1)),
            false,
        ),
        "serializable" => {
            let my_serializable = object(new(&MY_SERIALIZABLE, &[]));
            (
                Value::Array(PhpArray::list([my_serializable.clone(), my_serializable])),
                false,
            )
        }
        "foo-serializable" => {
            let scope = fixture("FooSerializable");
            (
                object(new(
                    &FOO_SERIALIZABLE,
                    &[(&scope, "foo", Value::from("bar"))],
                )),
                false,
            )
        }
        "spl-object-storage" => {
            // $value[new \stdClass()] = 345;
            let storage = SplObjectStorage::new();
            if let Value::Object(key) = StdClass::object(PhpArray::new()) {
                storage.attach(key, Value::Int(345));
            }
            (Value::new_object(storage), false)
        }
        "incomplete-class" => {
            let classes = Classes::new();
            let constants = Constants::empty();
            let incomplete = Unserializer::new(&classes, &constants)
                .allow_all()
                .unserialize(b"O:20:\"SomeNotExistingClass\":0:{}")
                .ok()
                .flatten()?;
            (incomplete, false)
        }
        "error" => (
            error("Error", php_array!["file" => TEST_FILE, "line" => 123], 234),
            false,
        ),
        "final-error" => (error(&final_error(), PhpArray::new(), 123), false),
        "final-array-iterator" => (
            Value::new_object(
                Subclass::named("FinalArrayIterator").instantiate(PhpArray::new(), 0),
            ),
            false,
        ),
        _ => return None,
    })
}

/// The cases of the fixture classes.
fn user_case(name: &str) -> Option<(Value, bool)> {
    Some(match name {
        "wakeup" => {
            let stdclass = "stdClass";
            let sub = new(
                &MY_WAKEUP,
                &[
                    (stdclass, "sub", Value::Int(123)),
                    (stdclass, "bis", Value::Int(123)),
                    (stdclass, "baz", Value::Int(123)),
                ],
            );
            let value = new(&MY_WAKEUP, &[(stdclass, "sub", object(sub))]);
            (object(value), false)
        }
        "clone" => (
            Value::Array(PhpArray::list([
                object(new(&MY_CLONEABLE, &[])),
                object(new(&MY_NOT_CLONEABLE, &[])),
            ])),
            false,
        ),
        "private" => {
            let scope = tests("MyPrivateValue");
            let properties = [
                (scope.as_str(), "prot", Value::Int(123)),
                (scope.as_str(), "priv", Value::Int(234)),
            ];
            (
                Value::Array(PhpArray::list([
                    object(new(&MY_PRIVATE_VALUE, &properties)),
                    object(new(&MY_PRIVATE_CHILD_VALUE, &properties)),
                ])),
                false,
            )
        }
        "var-on-sleep" => {
            let scope = fixture("GoodNight");
            let value = new(
                &GOOD_NIGHT,
                &[
                    (&scope, "foo", Value::from("afternoon")),
                    (&scope, "bar", Value::from("morning")),
                ],
            );
            value.unset("good");
            (object(value), false)
        }
        "final-stdclass" => (object(new(&FINAL_STD_CLASS, &[])), false),
        "wakeup-refl" => {
            // $value->bis = new \ReflectionClass($value); __sleep() leaves
            // it out
            let reflection = Value::new_object(GenericObject::new(
                "ReflectionClass",
                php_array!["name" => fixture("MyWakeup")],
            ));
            (
                object(new(&MY_WAKEUP, &[("stdClass", "bis", reflection)])),
                false,
            )
        }
        "abstract-parent" => {
            let scope = tests("AbstractClass");
            (
                object(new(
                    &CONCRETE_CLASS,
                    &[
                        (&scope, "foo", Value::Int(123)),
                        (&scope, "bar", Value::Int(234)),
                    ],
                )),
                false,
            )
        }
        _ => return more_user_case(name),
    })
}

fn more_user_case(name: &str) -> Option<(Value, bool)> {
    Some(match name {
        "private-constructor" => (
            object(new(
                &PRIVATE_CONSTRUCTOR,
                &[("stdClass", "prop", Value::from("bar"))],
            )),
            false,
        ),
        "php74-serializable" => (object(new(&PHP74_SERIALIZABLE, &[])), false),
        "__unserialize-but-no-__serialize" => (
            object(new(
                &UNSERIALIZE_BUT_NO_SERIALIZE,
                &[("stdClass", "foo", Value::from("ccc"))],
            )),
            false,
        ),
        "__serialize-but-no-__unserialize" => {
            let own = tests("__SerializeButNo__Unserialize");
            (
                object(new(
                    &SERIALIZE_BUT_NO_UNSERIALIZE,
                    &[
                        ("stdClass", "baz", Value::from("ccc")),
                        (&own, "bar", Value::from("ddd")),
                    ],
                )),
                false,
            )
        }
        "unit-enum" => (
            Value::Array(php_array![Value::new_object(
                php2rs_compatibility_tools::value::object::EnumCase::new(
                    fixture("FooUnitEnum"),
                    "Bar",
                    None
                )
            )]),
            true,
        ),
        "readonly" => {
            let scope = fixture("FooReadonly");
            (
                object(new(
                    &FOO_READONLY,
                    &[
                        (&scope, "name", Value::from("k")),
                        (&scope, "value", Value::from("v")),
                    ],
                )),
                false,
            )
        }
        "backed-property" => {
            let scope = fixture("BackedProperty");
            (
                object(new(
                    &BACKED_PROPERTY,
                    &[(&scope, "name", Value::from("name"))],
                )),
                false,
            )
        }
        _ => return None,
    })
}

#[rstest]
#[case::multiline_string("multiline-string")]
#[case::lf_ending_string("lf-ending-string")]
#[case::bool("bool")]
#[case::simple_array("simple-array")]
#[case::partially_indexed_array("partially-indexed-array")]
#[case::negative_keys("negative-keys")]
#[case::datetime("datetime")]
#[case::date_period("date-period")]
#[case::array_object_with_date("array-object-with-date")]
#[case::array_object("array-object")]
#[case::array_iterator("array-iterator")]
#[case::array_object_custom("array-object-custom")]
#[case::serializable("serializable")]
#[case::foo_serializable("foo-serializable")]
#[case::wakeup("wakeup")]
#[case::clone("clone")]
#[case::private("private")]
#[case::spl_object_storage("spl-object-storage")]
#[case::incomplete_class("incomplete-class")]
#[case::error("error")]
#[case::var_on_sleep("var-on-sleep")]
#[case::final_error("final-error")]
#[case::final_array_iterator("final-array-iterator")]
#[case::final_stdclass("final-stdclass")]
#[case::wakeup_refl("wakeup-refl")]
#[case::abstract_parent("abstract-parent")]
#[case::private_constructor("private-constructor")]
#[case::php74_serializable("php74-serializable")]
#[case::unserialize_but_no_serialize("__unserialize-but-no-__serialize")]
#[case::serialize_but_no_unserialize("__serialize-but-no-__unserialize")]
#[case::unit_enum("unit-enum")]
#[case::readonly("readonly")]
#[case::backed_property("backed-property")]
fn testExport(#[case] name: &str) -> TestResult {
    if std::fs::metadata(FIXTURES_DIR).is_err() {
        eprintln!("upstream/ not fetched: skipping testExport");
        return Ok(());
    }
    let (value, static_expected) = case(name).ok_or(name)?;
    let (code, is_static) = VarExporter::export_static(&value)?;
    assert_eq!(is_static, static_expected);

    let code = String::from_utf8(code)?;
    let dump = format!("<?php\n\nreturn {code};\n").replace(
        // the exported string escapes the separators of a Windows path
        &format!("'{}'", TEST_FILE.replace('\\', "\\\\")),
        "\\dirname(__DIR__).\\DIRECTORY_SEPARATOR.'VarExporterTest.php'",
    );
    let expected = std::fs::read_to_string(format!("{FIXTURES_DIR}/{name}.php"))?;
    assert_eq!(dump, expected);

    if name == "incomplete-class" || is_static {
        // A static value is the value itself (assertSame)
        return Ok(());
    }
    // include: the code read back gives the same value
    let copy = include_exported(format!("<?php\n\nreturn {code};\n").as_bytes())
        .map_err(|e| e.message)??;
    assert_eq!(VarExporter::export(&copy)?, code);
    Ok(())
}

#[test]
fn testPhpIncompleteClassesAreForbidden() {
    let result = Registry::unserialize(
        PhpArray::new(),
        &PhpArray::list([Value::from("O:20:\"SomeNotExistingClass\":0:{}")]),
        &Classes::new(),
    );
    assert_eq!(
        result,
        Err(Exception::ClassNotFound(
            "Class \"SomeNotExistingClass\" not found.".to_owned()
        ))
    );
}

#[test]
fn testLoadingLegacyExportedCodeThrows() -> TestResult {
    let Ok(source) = std::fs::read(format!("{FIXTURES_DIR}/legacy-exported-code.php")) else {
        eprintln!("upstream/ not fetched: skipping testLoadingLegacyExportedCodeThrows");
        return Ok(());
    };
    let result = include_exported(&source).map_err(|e| e.message)?;
    assert_eq!(
        result,
        Err(Exception::Logic(
            "Code exported by symfony/var-exporter < 8.1 cannot be loaded anymore and must be regenerated."
                .to_owned()
        ))
    );
    Ok(())
}

/// `provideFailingSerialization()`'s values, but the array that holds a
/// reference to itself.
fn failing(name: &str) -> Value {
    let reflection = |class: &str| Value::new_object(GenericObject::new(class, PhpArray::new()));
    match name {
        "reflection_class" => reflection("ReflectionClass"),
        "reflection_type" => reflection("ReflectionNamedType"),
        "reflection_generator" => reflection("ReflectionGenerator"),
        "closure" | "generator_closure" => Closure::object(|_| Value::Null),
        "spl_file_info" => reflection("SplFileInfo"),
        "resource" | "resource_in_array" => {
            let handle = fopen(TEST_FILE.as_bytes(), b"r")
                .ok()
                .flatten()
                .map_or(Value::Null, Value::Resource);
            if name == "resource" {
                handle
            } else {
                Value::Array(PhpArray::list([handle]))
            }
        }
        // new class {}
        _ => reflection(&format!("class@anonymous\0{TEST_FILE}:105$0")),
    }
}

#[rstest]
#[case::reflection_class("reflection_class")]
#[case::reflection_type("reflection_type")]
#[case::reflection_generator("reflection_generator")]
#[case::closure("closure")]
#[case::generator_closure("generator_closure")]
#[case::spl_file_info("spl_file_info")]
#[case::resource("resource")]
#[case::resource_in_array("resource_in_array")]
#[case::anonymous_class("anonymous_class")]
fn testFailingSerialization(#[case] name: &str) {
    let value = failing(name);
    if value.is_null() {
        eprintln!("upstream/ not fetched: skipping testFailingSerialization");
        return;
    }
    let error = VarExporter::export(&value)
        .map(|_| ())
        .map_err(Exception::from);
    assert!(
        matches!(&error, Err(Exception::NotInstantiableType(m))
            if m.starts_with("Type \"") && m.ends_with("\" is not instantiable.")),
        "{error:?}"
    );
}

#[test]
fn testHashContext() -> TestResult {
    let value = HashContext::init("md5")?;
    value.update(b"foo")?;

    let exported = VarExporter::export(&Value::new_object(value.copy()?))?;
    let copy = include_exported(format!("<?php return {exported};").as_bytes())
        .map_err(|e| e.message)??;
    let Value::Object(copy) = copy else {
        return Err("an object".into());
    };
    let copy = copy.downcast_ref::<HashContext>().ok_or("a HashContext")?;

    value.update(b"bar")?;
    copy.update(b"bar")?;

    assert_eq!(value.finalize()?, copy.finalize()?);
    Ok(())
}

#[test]
fn testBcMathNumber() -> TestResult {
    let value = BcNumber::new(&Value::from("9999.99")).map_err(|e| e.message.to_string())?;
    let marshalled = VarExporter::export(&Value::new_object(value.clone()))?;
    let copy = include_exported(format!("<?php return {marshalled};").as_bytes())
        .map_err(|e| e.message)??;

    let Value::Object(copy) = copy else {
        return Err("an object".into());
    };
    let copy = copy.downcast_ref::<BcNumber>().ok_or("a BcMath\\Number")?;
    assert_eq!(value.to_php_string(), copy.to_php_string());
    assert!(value.compare(copy).is_eq());
    Ok(())
}

#[test]
fn testSleepListingUninitializedTypedPropertyEmitsNoNotice() -> TestResult {
    let scope = fixture("SleepUninitializedBase");
    let value = object(new(
        &SLEEP_UNINITIALIZED,
        &[(&scope, "set", Value::from("hello"))],
    ));
    let (result, errors) = error_handler::collect(|| VarExporter::export(&value));
    result?;
    assert!(errors.is_empty(), "{errors:?}");
    Ok(())
}

#[test]
fn testUnicodeDirectionality() -> TestResult {
    assert_eq!(
        "\"\\0\\r\\u{202A}\\u{202B}\\u{202D}\\u{202E}\\u{2066}\\u{2067}\\u{2068}\\u{202C}\\u{2069}\\n\"",
        VarExporter::export(&Value::from(
            "\0\r\u{202A}\u{202B}\u{202D}\u{202E}\u{2066}\u{2067}\u{2068}\u{202C}\u{2069}\n"
        ))?
    );
    Ok(())
}

#[test]
fn testFlatArrayIndent() -> TestResult {
    let o = StdClass::object(php_array!["msg" => "line1\nline2"]);
    let exported = VarExporter::export(&o)?;

    assert!(
        exported.contains("['line1'.\"\\n\"\n                .'line2']"),
        "{exported}"
    );
    Ok(())
}
