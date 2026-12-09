//! Fixtures and helpers shared by the tests: the fixture classes of
//! `Tests/Fixtures/` declared in the class table, and objects of them.
//!
//! Upstream: none

use std::error::Error;
use std::sync::Once;

use php_value::object::{EnumCase, GenericObject, StdClass};
use php_value::reflection::{ClassInfo, PropertyInfo, PropertyStore, Visibility};
use php_value::{Key, PhpArray, PhpObject, Value};
use symfony_type_info::{ShapeItem, Type, TypeIdentifier, class_table};

pub type TestResult = Result<(), Box<dyn Error>>;

pub const DUMMY_ENUM: &str = "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\DummyEnum";
pub const DUMMY_BACKED_ENUM: &str =
    "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\DummyBackedEnum";
pub const TEST_CASE: &str = "PHPUnit\\Framework\\TestCase";

/// The test classes that use `self::class` and `$this`.
const TEST_CLASSES: &[&str] = &[
    "Symfony\\Component\\TypeInfo\\Tests\\Type\\ObjectTypeTest",
    "Symfony\\Component\\TypeInfo\\Tests\\Type\\GenericTypeTest",
    "Symfony\\Component\\TypeInfo\\Tests\\TypeFactoryTest",
];

/// The class of an anonymous `new class implements \ArrayAccess`.
pub const ARRAY_ACCESS_CLASS: &str = "ArrayAccess@anonymous";
/// The class of an anonymous `new class implements \Countable`.
pub const COUNTABLE_CLASS: &str = "Countable@anonymous";

static DECLARE: Once = Once::new();

/// Declares the fixture classes (once per test binary).
pub fn fixtures() {
    DECLARE.call_once(|| {
        let mut test_case = ClassInfo::new(TEST_CASE);
        test_case.interfaces = vec![
            "PHPUnit\\Framework\\Reorderable".to_owned(),
            "PHPUnit\\Framework\\SelfDescribing".to_owned(),
            "PHPUnit\\Framework\\Test".to_owned(),
            "Countable".to_owned(),
        ];
        for class in TEST_CLASSES {
            class_table::declare_class(ClassInfo::new(class).extends(&test_case));
        }
        class_table::declare_class(test_case);
        class_table::declare_enum(DUMMY_ENUM, None, &[]);
        class_table::declare_enum(DUMMY_BACKED_ENUM, Some(TypeIdentifier::String), &[]);
        class_table::declare_class(ClassInfo::new(ARRAY_ACCESS_CLASS).implements("ArrayAccess"));
        class_table::declare_class(ClassInfo::new(COUNTABLE_CLASS).implements("Countable"));
    });
}

/// `$this` in a test class: an object of `class`.
pub fn this(class: &str) -> Value {
    fixtures();
    Value::new_object(GenericObject::new(class, PhpArray::new()))
}

/// `new $class()` of a declared class without properties.
pub fn instance(class: &str) -> Value {
    this(class)
}

/// A case of a fixture enum: `DummyEnum::ONE` or `DummyBackedEnum::ONE`.
pub fn dummy_enum_one() -> Value {
    fixtures();
    Value::new_object(EnumCase::new(DUMMY_ENUM, "ONE", None))
}

pub fn dummy_backed_enum_one() -> Value {
    fixtures();
    Value::new_object(EnumCase::new(
        DUMMY_BACKED_ENUM,
        "ONE",
        Some(Value::from("one")),
    ))
}

/// An array from key/value pairs.
pub fn arr(pairs: &[(Key, Value)]) -> Value {
    let mut array = PhpArray::new();
    for (k, v) in pairs {
        array.insert(k.clone(), v.clone());
    }
    Value::Array(array)
}

/// A list array.
pub fn list(values: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

/// `(object) $array`.
pub fn std_object(pairs: &[(Key, Value)]) -> Value {
    let Value::Array(array) = arr(pairs) else {
        unreachable!("arr() gives an array")
    };
    StdClass::object(array)
}

/// A string key.
pub fn k(key: &str) -> Key {
    Key::from_bytes(key.as_bytes())
}

/// An int key.
pub const fn i(key: i64) -> Key {
    Key::Int(key)
}

pub fn s(value: &str) -> Value {
    Value::from(value)
}

/// `['type' => $type, 'optional' => $optional]`.
pub const fn item(ty: Type, optional: bool) -> ShapeItem {
    ShapeItem::new(ty, optional)
}

/// An object of an anonymous class with declared properties: `public`
/// ones and others, each with its value or uninitialized (`None`).
#[derive(Debug)]
pub struct Instance {
    info: ClassInfo,
    store: PropertyStore,
}

impl Instance {
    pub fn object(properties: &[(&str, Visibility, &str, Option<Value>)]) -> Value {
        let mut info = ClassInfo::new("class@anonymous");
        for (name, visibility, ty, _) in properties {
            let mut property = PropertyInfo::new(name).typed(ty);
            property.visibility = *visibility;
            info = info.property(property);
        }
        let store = PropertyStore::new(&info);
        for (name, _, _, value) in properties {
            if let Some(value) = value {
                store.set(name, value.clone());
            }
        }
        Value::new_object(Self { info, store })
    }
}

impl PhpObject for Instance {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}
