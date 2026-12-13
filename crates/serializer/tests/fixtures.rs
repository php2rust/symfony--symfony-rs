//! Fixture classes of symfony/serializer's tests that more than one test
//! file uses: the `NormalizableInterface` and `DenormalizableInterface`
//! dummies, as objects whose methods are Rust functions.
//!
//! Upstream: symfony/serializer Tests/Fixtures/Dummy.php Tests/Fixtures/ScalarDummy.php Tests/Fixtures/TraversableDummy.php Tests/Fixtures/ScalarTraversableDummy.php Tests/Fixtures/NormalizableTraversableDummy.php Tests/Fixtures/DenormalizableDummy.php Tests/Dummy/DummyClassOne.php Tests/Dummy/DummyClassTwo.php

use std::sync::Arc;

use php_value::reflection::{ClassInfo, PropertyInfo, PropertyStore};
use php_value::{Object, PhpArray, PhpObject, Thrown, Value, php_array};
use symfony_serializer::normalizer::custom_normalizer::{
    DENORMALIZABLE_INTERFACE, NORMALIZABLE_INTERFACE,
};
use symfony_type_info::class_table;

const FIXTURES: &str = "Symfony\\Component\\Serializer\\Tests\\Fixtures\\";

/// `ScalarDummy`.
pub const SCALAR_DUMMY: &str = "Symfony\\Component\\Serializer\\Tests\\Fixtures\\ScalarDummy";
/// `DenormalizableDummy`.
pub const DENORMALIZABLE_DUMMY: &str =
    "Symfony\\Component\\Serializer\\Tests\\Fixtures\\DenormalizableDummy";

/// `$this->normalize($normalizer, $format, $context)`.
type Normalize = fn(&Fixture, Option<&str>) -> Value;
/// `$this->denormalize($denormalizer, $data, $format, $context)`.
type Denormalize = fn(&Fixture, Value, Option<&str>);

/// An object of one of the fixture classes.
#[derive(Debug)]
pub struct Fixture {
    class: &'static str,
    interfaces: &'static [&'static str],
    properties: PropertyStore,
    normalize: Option<Normalize>,
    denormalize: Option<Denormalize>,
    traversable: bool,
}

impl Fixture {
    /// A property's value (`null` when unset).
    pub fn get(&self, name: &str) -> Value {
        self.properties.get(name).unwrap_or(Value::Null)
    }

    /// `$this->$name = $value`.
    pub fn set(&self, name: &str, value: Value) {
        self.properties.set(name, value);
    }
}

fn format_of(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_string)
        .map(|s| String::from_utf8_lossy(s.as_bytes()).into_owned())
}

impl PhpObject for Fixture {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        self.properties.to_array()
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.properties)
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class)
            || self
                .interfaces
                .iter()
                .any(|i| i.eq_ignore_ascii_case(class))
            || (self.traversable
                && ["Traversable", "IteratorAggregate"]
                    .iter()
                    .any(|i| i.eq_ignore_ascii_case(class)))
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = Vec::new();
        if self.normalize.is_some() {
            methods.push("normalize".to_owned());
        }
        if self.denormalize.is_some() {
            methods.push("denormalize".to_owned());
        }
        if self.traversable {
            methods.push("getIterator".to_owned());
        }
        methods
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "normalize" => {
                let normalize = self.normalize?;
                let format = format_of(arguments.get(1));
                Some(Ok(normalize(self, format.as_deref())))
            }
            "denormalize" => {
                let denormalize = self.denormalize?;
                let format = format_of(arguments.get(2));
                let data = arguments.get(1).cloned().unwrap_or(Value::Null);
                denormalize(self, data, format.as_deref());
                Some(Ok(Value::Null))
            }
            _ => None,
        }
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        self.traversable.then(|| {
            Ok(self
                .properties
                .to_array()
                .iter()
                .map(|(k, v)| (k.to_value(), v.clone()))
                .collect())
        })
    }
}

/// Declares `class` with `interfaces` in the class table and registers
/// how to create its objects.
fn declare(
    short: &str,
    interfaces: &'static [&'static str],
    make: fn() -> Fixture,
) -> &'static str {
    declare_with_properties(short, interfaces, &[], make)
}

/// [`declare`] with the public `properties` the class declares.
fn declare_with_properties(
    short: &str,
    interfaces: &'static [&'static str],
    properties: &[&str],
    make: fn() -> Fixture,
) -> &'static str {
    let class: &'static str = Box::leak(format!("{FIXTURES}{short}").into_boxed_str());
    let mut info = ClassInfo::new(class);
    for name in properties {
        info = info.property(PropertyInfo::new(name));
    }
    info.interfaces = interfaces.iter().map(|i| (*i).to_owned()).collect();
    class_table::declare_class(info);
    symfony_serializer::php::register_class(
        class,
        Arc::new(move || php_value::value::new_object(make())),
    );
    class
}

const NORMALIZABLE_BOTH: &[&str] = &[NORMALIZABLE_INTERFACE, DENORMALIZABLE_INTERFACE];
const NORMALIZABLE: &[&str] = &[NORMALIZABLE_INTERFACE];
const DENORMALIZABLE: &[&str] = &[DENORMALIZABLE_INTERFACE];

fn scalar_dummy() -> Fixture {
    Fixture {
        class: SCALAR_DUMMY,
        interfaces: NORMALIZABLE_BOTH,
        properties: PropertyStore::from_array(
            php_array! {"foo" => Value::Null, "xmlFoo" => Value::Null},
        ),
        normalize: Some(|this, format| {
            this.get(if format == Some("xml") {
                "xmlFoo"
            } else {
                "foo"
            })
        }),
        denormalize: Some(|this, data, format| {
            this.set(
                if format == Some("xml") {
                    "xmlFoo"
                } else {
                    "foo"
                },
                data,
            );
        }),
        traversable: false,
    }
}

fn traversable_properties() -> PropertyStore {
    PropertyStore::from_array(php_array! {"foo" => "foo", "bar" => "bar"})
}

/// `new ScalarDummy()` (declares the class on first use).
pub fn new_scalar_dummy() -> Object {
    declare("ScalarDummy", NORMALIZABLE_BOTH, scalar_dummy);
    php_value::value::new_object(scalar_dummy())
}

/// `new ScalarTraversableDummy()`: normalizes to `'normalized'`.
pub fn new_scalar_traversable_dummy() -> Object {
    let make = || Fixture {
        class: "Symfony\\Component\\Serializer\\Tests\\Fixtures\\ScalarTraversableDummy",
        interfaces: NORMALIZABLE,
        properties: traversable_properties(),
        normalize: Some(|_, _| Value::from("normalized")),
        denormalize: None,
        traversable: true,
    };
    declare("ScalarTraversableDummy", NORMALIZABLE, make);
    php_value::value::new_object(make())
}

/// `new TraversableDummy()`: an `IteratorAggregate` over its two
/// properties.
pub fn new_traversable_dummy() -> Object {
    const TRAVERSABLE: &[&str] = &["IteratorAggregate", "Traversable"];
    let make = || Fixture {
        class: "Symfony\\Component\\Serializer\\Tests\\Fixtures\\TraversableDummy",
        interfaces: TRAVERSABLE,
        properties: traversable_properties(),
        normalize: None,
        denormalize: None,
        traversable: true,
    };
    declare_with_properties("TraversableDummy", TRAVERSABLE, &["foo", "bar"], make);
    php_value::value::new_object(make())
}

/// `new NormalizableTraversableDummy()`.
pub fn new_normalizable_traversable_dummy() -> Object {
    let make = || Fixture {
        class: "Symfony\\Component\\Serializer\\Tests\\Fixtures\\NormalizableTraversableDummy",
        interfaces: NORMALIZABLE_BOTH,
        properties: traversable_properties(),
        normalize: Some(|_, _| {
            Value::Array(php_array! {"foo" => "normalizedFoo", "bar" => "normalizedBar"})
        }),
        denormalize: Some(|_, _, _| {}),
        traversable: true,
    };
    declare("NormalizableTraversableDummy", NORMALIZABLE_BOTH, make);
    php_value::value::new_object(make())
}

/// `new Dummy()`: normalizes to its four properties.
pub fn new_dummy() -> Object {
    let make = || Fixture {
        class: "Symfony\\Component\\Serializer\\Tests\\Fixtures\\Dummy",
        interfaces: NORMALIZABLE_BOTH,
        properties: PropertyStore::from_array(php_array! {
            "foo" => Value::Null, "bar" => Value::Null, "baz" => Value::Null, "qux" => Value::Null,
        }),
        normalize: Some(|this, _| Value::Array(this.properties.to_array())),
        denormalize: Some(|this, data, _| {
            for name in ["foo", "bar", "baz", "qux"] {
                let value = data
                    .as_array()
                    .and_then(|a| a.get(&name.into()))
                    .cloned()
                    .unwrap_or(Value::Null);
                this.set(name, value);
            }
        }),
        traversable: false,
    };
    declare_with_properties(
        "Dummy",
        NORMALIZABLE_BOTH,
        &["foo", "bar", "baz", "qux"],
        make,
    );
    php_value::value::new_object(make())
}

/// Declares `DenormalizableDummy`.
pub fn declare_denormalizable_dummy() {
    declare("DenormalizableDummy", DENORMALIZABLE, || Fixture {
        class: DENORMALIZABLE_DUMMY,
        interfaces: DENORMALIZABLE,
        properties: PropertyStore::from_array(PhpArray::new()),
        normalize: None,
        denormalize: Some(|_, _, _| {}),
        traversable: false,
    });
}

/// The fixture behind an object.
pub fn fixture(value: &Value) -> &Fixture {
    value
        .as_object()
        .and_then(|o| o.downcast_ref::<Fixture>())
        .expect("a fixture object")
}

/// `Tests\Dummy\DummyClassOne`.
pub const DUMMY_CLASS_ONE: &str = "Symfony\\Component\\Serializer\\Tests\\Dummy\\DummyClassOne";
/// `Tests\Dummy\DummyClassTwo`.
pub const DUMMY_CLASS_TWO: &str = "Symfony\\Component\\Serializer\\Tests\\Dummy\\DummyClassTwo";

/// Declares `DummyClassOne` and `DummyClassTwo` with their properties and
/// attributes, as PHP reflects them.
pub fn declare_dummy_classes() {
    use php_value::reflection::PropertyInfo;
    use symfony_serializer::php::attribute::{self, Attribute, ClassAttributes};

    const ATTRIBUTE: &str = "Symfony\\Component\\Serializer\\Attribute\\";
    let attr = |short: &str, arguments: PhpArray| {
        Attribute::new(&format!("{ATTRIBUTE}{short}"), arguments)
    };

    class_table::declare_class(
        ClassInfo::new(DUMMY_CLASS_ONE)
            .property(PropertyInfo::new("code").typed("string"))
            .property(PropertyInfo::new("name").typed("string")),
    );
    attribute::declare(
        DUMMY_CLASS_ONE,
        ClassAttributes {
            properties: vec![
                (
                    "code".to_owned(),
                    vec![
                        attr("MaxDepth", php_array![1]),
                        attr("Groups", php_array![php_array!["book:read", "book:write"]]),
                        attr("SerializedName", php_array!["identifier"]),
                        attr("Ignore", PhpArray::new()),
                        attr(
                            "Context",
                            php_array![
                                "normalizationContext" => php_array!["groups" => php_array!["book:read"]],
                                "denormalizationContext" => php_array!["groups" => php_array!["book:write"]],
                            ],
                        ),
                    ],
                ),
                (
                    "name".to_owned(),
                    vec![attr("SerializedPath", php_array!["[data][name]"])],
                ),
            ],
            ..ClassAttributes::default()
        },
    );
    class_table::declare_class(
        ClassInfo::new(DUMMY_CLASS_TWO).property(PropertyInfo::new("child").typed(DUMMY_CLASS_ONE)),
    );
    attribute::declare(
        DUMMY_CLASS_TWO,
        ClassAttributes {
            properties: vec![(
                "child".to_owned(),
                vec![attr("SerializedName", php_array!["nested"])],
            )],
            ..ClassAttributes::default()
        },
    );
}

/// `new DummyClassOne()` or `new DummyClassTwo()`: typed properties stay
/// uninitialized.
pub fn new_dummy_class(class: &str) -> Value {
    Value::new_object(php_value::object::GenericObject::new(
        class,
        PhpArray::new(),
    ))
}

/// `Symfony\Component\Uid\Uuid`.
pub const UUID: &str = "Symfony\\Component\\Uid\\Uuid";

/// `Symfony\Component\Uid\Exception\InvalidArgumentException`.
const UID_INVALID_ARGUMENT: &str = "Symfony\\Component\\Uid\\Exception\\InvalidArgumentException";

/// Declares a stand-in for symfony/uid (not ported): `AbstractUid` and
/// `Uuid`, whose `fromString()` refuses what the tests give it as
/// `Uuid::fromString()` does: a non-string with PHP's `TypeError`, a
/// string that is no UUID with `InvalidArgumentException('Invalid UUID.')`.
pub fn declare_uid() {
    use symfony_serializer::normalizer::uid_normalizer::ABSTRACT_UID;

    if symfony_serializer::php::class_exists(UUID) {
        return;
    }
    class_table::declare_class(ClassInfo::new(ABSTRACT_UID));
    class_table::declare_class(ClassInfo::new(UUID).extends_name(ABSTRACT_UID));
    class_table::declare_class(
        ClassInfo::new(UID_INVALID_ARGUMENT).extends_name("InvalidArgumentException"),
    );
    symfony_serializer::php::register_static_method(
        UUID,
        "fromString",
        Arc::new(|arguments: &[Value]| {
            let uuid = arguments.first().cloned().unwrap_or(Value::Null);
            if !matches!(uuid, Value::String(_)) {
                return Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{UUID}::fromString(): Argument #1 ($uuid) must be of type string, {} given",
                        uuid.debug_type()
                    ),
                    0,
                ));
            }
            Err(Thrown::new(UID_INVALID_ARGUMENT, "Invalid UUID.", 0))
        }),
    );
}
