//! Port of the test subjects: `Tests/Subject.php`,
//! `Tests/MarkingStore/{SubjectWithType,SubjectWithEnum,SubjectWithProperties,TestEnum}.php`,
//! `RegistryTest`'s `Subject1` and `Subject2`, `MethodMarkingStoreTest`'s
//! `ParentWithProperty` and `ChildInheritingProperty`, and the anonymous value
//! objects with `__toString()`.
//!
//! Each is a PHP object with its class description and property store, so
//! `MethodMarkingStore` calls and reads it as PHP code outside the class
//! would.
//!
//! Upstream: symfony/workflow Tests/Subject.php Tests/MarkingStore/SubjectWithType.php Tests/MarkingStore/SubjectWithEnum.php Tests/MarkingStore/SubjectWithProperties.php Tests/MarkingStore/TestEnum.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyStore, Visibility,
};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Thrown, Value};

pub const SUBJECT: &str = "Symfony\\Component\\Workflow\\Tests\\Subject";
pub const SUBJECT1: &str = "Symfony\\Component\\Workflow\\Tests\\Subject1";
pub const SUBJECT2: &str = "Symfony\\Component\\Workflow\\Tests\\Subject2";
pub const SUBJECT_WITH_TYPE: &str =
    "Symfony\\Component\\Workflow\\Tests\\MarkingStore\\SubjectWithType";
pub const SUBJECT_WITH_ENUM: &str =
    "Symfony\\Component\\Workflow\\Tests\\MarkingStore\\SubjectWithEnum";
pub const SUBJECT_WITH_PROPERTIES: &str =
    "Symfony\\Component\\Workflow\\Tests\\MarkingStore\\SubjectWithProperties";
pub const TEST_ENUM: &str = "Symfony\\Component\\Workflow\\Tests\\MarkingStore\\TestEnum";
pub const PARENT_WITH_PROPERTY: &str =
    "Symfony\\Component\\Workflow\\Tests\\MarkingStore\\ParentWithProperty";
pub const CHILD_INHERITING_PROPERTY: &str =
    "Symfony\\Component\\Workflow\\Tests\\MarkingStore\\ChildInheritingProperty";

type Body = fn(&TestObject, &str, &[Value]) -> Option<Result<Value, Thrown>>;

/// A test class's object: its description, properties and method bodies.
pub struct TestObject {
    info: &'static ClassInfo,
    store: PropertyStore,
    body: Body,
}

impl std::fmt::Debug for TestObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestObject")
            .field("class", &self.info.name)
            .finish_non_exhaustive()
    }
}

impl TestObject {
    pub fn object(info: &'static ClassInfo, body: Body) -> Arc<Self> {
        Arc::new(Self {
            info,
            store: PropertyStore::new(info),
            body,
        })
    }

    /// The value of a property, or null.
    pub fn get(&self, name: &str) -> Value {
        self.store.get(name).unwrap_or(Value::Null)
    }

    pub fn set(&self, name: &str, value: Value) {
        self.store.set(name, value);
    }

    /// `$this->$name` of a typed property, from inside the class.
    fn typed(&self, name: &str) -> Result<Value, Thrown> {
        self.store.get(name).ok_or_else(|| {
            Thrown::new(
                "Error",
                format!(
                    "Typed property {}::${name} must not be accessed before initialization",
                    self.info.name
                ),
                0,
            )
        })
    }
}

impl PhpObject for TestObject {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.info.is_a(class)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        (self.body)(self, name, arguments)
    }
}

fn arg(arguments: &[Value], index: usize) -> Value {
    arguments.get(index).cloned().unwrap_or(Value::Null)
}

fn array_arg(arguments: &[Value], index: usize) -> Value {
    arguments
        .get(index)
        .cloned()
        .unwrap_or_else(|| Value::Array(PhpArray::new()))
}

// Tests\Subject

static SUBJECT_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    ClassInfo::new(SUBJECT)
        .property(
            PropertyInfo::new("marking")
                .visibility(Visibility::Private)
                .typed("string|array|null"),
        )
        .property(
            PropertyInfo::new("context")
                .visibility(Visibility::Private)
                .typed("array")
                .default_value(Value::Array(PhpArray::new())),
        )
        .method(
            MethodInfo::new("__construct")
                .parameter(ParameterInfo::new("marking").optional(Value::Null)),
        )
        .method(MethodInfo::new("getMarking").returns("string|array|null"))
        .method(
            MethodInfo::new("setMarking")
                .parameter(ParameterInfo::new("marking"))
                .parameter(
                    ParameterInfo::new("context")
                        .typed("array")
                        .optional(Value::Array(PhpArray::new())),
                )
                .returns("void"),
        )
        .method(MethodInfo::new("getContext").returns("array"))
});

fn subject_body(
    object: &TestObject,
    name: &str,
    arguments: &[Value],
) -> Option<Result<Value, Thrown>> {
    Some(match name {
        "getMarking" => object.typed("marking"),
        "setMarking" => {
            object.set("marking", arg(arguments, 0));
            object.set("context", array_arg(arguments, 1));
            Ok(Value::Null)
        }
        "getContext" => object.typed("context"),
        _ => return None,
    })
}

/// `Tests\Subject`.
pub struct Subject(pub Arc<TestObject>);

impl Subject {
    /// `new Subject()`.
    pub fn new() -> Self {
        Self::with(Value::Null)
    }

    /// `new Subject($marking)`.
    pub fn with(marking: Value) -> Self {
        let object = TestObject::object(&SUBJECT_CLASS, subject_body);
        object.set("marking", marking);
        Self(object)
    }

    pub fn object(&self) -> Object {
        self.0.clone()
    }

    /// `setMarking($marking)` with places.
    pub fn set_marking(&self, places: &[(&str, i64)]) {
        self.0.set("marking", Value::Array(places_array(places)));
        self.0.set("context", Value::Array(PhpArray::new()));
    }

    pub fn get_marking(&self) -> Value {
        self.0.get("marking")
    }

    pub fn get_context(&self) -> Value {
        self.0.get("context")
    }
}

/// `['a' => 1, ...]`.
pub fn places_array(places: &[(&str, i64)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (place, count) in places {
        array.insert(*place, Value::Int(*count));
    }
    array
}

// RegistryTest's Subject1 and Subject2, and stdClass.

static SUBJECT1_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| ClassInfo::new(SUBJECT1));
static SUBJECT2_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| ClassInfo::new(SUBJECT2));
static STD_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| ClassInfo::new("stdClass"));

pub fn no_methods(_: &TestObject, _: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
    None
}

pub fn subject1() -> Object {
    TestObject::object(&SUBJECT1_CLASS, no_methods)
}

pub fn subject2() -> Object {
    TestObject::object(&SUBJECT2_CLASS, no_methods)
}

// InstanceOfSupportStrategyTest's own Subject1 and Subject2.

static STRATEGY_SUBJECT1_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    ClassInfo::new("Symfony\\Component\\Workflow\\Tests\\SupportStrategy\\Subject1")
});

/// `new SupportStrategy\Subject1()`.
pub fn strategy_subject1() -> Object {
    TestObject::object(&STRATEGY_SUBJECT1_CLASS, no_methods)
}

pub fn std_class() -> Object {
    TestObject::object(&STD_CLASS, no_methods)
}

// MarkingStore\SubjectWithType

static SUBJECT_WITH_TYPE_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    ClassInfo::new(SUBJECT_WITH_TYPE)
        .property(
            PropertyInfo::new("marking")
                .visibility(Visibility::Private)
                .typed("string"),
        )
        .method(MethodInfo::new("getMarking").returns("string"))
        .method(
            MethodInfo::new("setMarking")
                .parameter(ParameterInfo::new("type").typed("string"))
                .returns("void"),
        )
        .method(MethodInfo::new("getMarking2").returns("string"))
});

fn subject_with_type_body(
    object: &TestObject,
    name: &str,
    arguments: &[Value],
) -> Option<Result<Value, Thrown>> {
    Some(match name {
        // getMarking2(): a typo made on purpose, it reads $this->marking.
        "getMarking" | "getMarking2" => object.typed("marking"),
        "setMarking" => {
            object.set("marking", arg(arguments, 0));
            Ok(Value::Null)
        }
        _ => return None,
    })
}

/// `new SubjectWithType()`.
pub fn subject_with_type() -> Arc<TestObject> {
    TestObject::object(&SUBJECT_WITH_TYPE_CLASS, subject_with_type_body)
}

// MarkingStore\TestEnum and SubjectWithEnum

/// `TestEnum::Foo` (`'foo'`) and `TestEnum::Bar` (`'bar'`).
pub static TEST_ENUM_CASES: LazyLock<Vec<EnumCase>> = LazyLock::new(|| {
    EnumCase::declare(
        TEST_ENUM,
        &[
            ("Foo".to_owned(), Some(Value::string("foo"))),
            ("Bar".to_owned(), Some(Value::string("bar"))),
        ],
    )
});

pub fn test_enum(case: &str) -> Value {
    TEST_ENUM_CASES
        .iter()
        .find(|c| c.name() == case)
        .map_or(Value::Null, |c| Value::Object(c.clone().object()))
}

/// The constants and enums the marking store may name.
pub fn enums() -> Arc<Registry> {
    let mut registry = Registry::empty();
    registry.define_enum(TEST_ENUM, TEST_ENUM_CASES.clone());
    Arc::new(registry)
}

static SUBJECT_WITH_ENUM_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    subject_with_enum_class(
        ParameterInfo::new("marking")
            .typed("Symfony\\Component\\Workflow\\Tests\\MarkingStore\\TestEnum"),
    )
});

static SUBJECT_WITH_OPTIONAL_ENUM_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    subject_with_enum_class(
        ParameterInfo::new("marking")
            .typed("Symfony\\Component\\Workflow\\Tests\\MarkingStore\\TestEnum")
            .optional(test_enum("Foo")),
    )
});

/// `SubjectWithEnum`, whose setter has the parameter `marking`.
fn subject_with_enum_class(marking: ParameterInfo) -> ClassInfo {
    ClassInfo::new(SUBJECT_WITH_ENUM)
        .property(
            PropertyInfo::new("marking")
                .visibility(Visibility::Private)
                .typed("?Symfony\\Component\\Workflow\\Tests\\MarkingStore\\TestEnum")
                .default_value(Value::Null),
        )
        .property(
            PropertyInfo::new("context")
                .visibility(Visibility::Private)
                .typed("array")
                .default_value(Value::Array(PhpArray::new())),
        )
        .method(
            MethodInfo::new("getMarking")
                .returns("?Symfony\\Component\\Workflow\\Tests\\MarkingStore\\TestEnum"),
        )
        .method(
            MethodInfo::new("setMarking")
                .parameter(marking)
                .parameter(
                    ParameterInfo::new("context")
                        .typed("array")
                        .optional(Value::Array(PhpArray::new())),
                )
                .returns("void"),
        )
        .method(MethodInfo::new("getContext").returns("array"))
}

/// The anonymous class of testSetMarkingWithOptionalBackedEnumParameter:
/// `setMarking(TestEnum $marking = TestEnum::Foo, array $context = [])`.
pub fn subject_with_optional_enum(marking: Value) -> Arc<TestObject> {
    let object = TestObject::object(&SUBJECT_WITH_OPTIONAL_ENUM_CLASS, subject_body);
    object.set("marking", marking);
    object
}

/// `new SubjectWithEnum($marking)`.
pub fn subject_with_enum(marking: Value) -> Arc<TestObject> {
    let object = TestObject::object(&SUBJECT_WITH_ENUM_CLASS, subject_body);
    object.set("marking", marking);
    object
}

// MarkingStore\SubjectWithProperties

static SUBJECT_WITH_PROPERTIES_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    ClassInfo::new(SUBJECT_WITH_PROPERTIES)
        .property(PropertyInfo::new("marking").typed("array"))
        .property(PropertyInfo::new("place").typed("string"))
        .method(
            MethodInfo::new("getMarking")
                .visibility(Visibility::Private)
                .returns("array"),
        )
});

fn subject_with_properties_body(
    object: &TestObject,
    name: &str,
    _arguments: &[Value],
) -> Option<Result<Value, Thrown>> {
    match name {
        "getMarking" => Some(object.typed("marking")),
        _ => None,
    }
}

/// `new SubjectWithProperties()`.
pub fn subject_with_properties() -> Arc<TestObject> {
    TestObject::object(&SUBJECT_WITH_PROPERTIES_CLASS, subject_with_properties_body)
}

// MethodMarkingStoreTest's ParentWithProperty / ChildInheritingProperty

static PARENT_WITH_PROPERTY_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    ClassInfo::new(PARENT_WITH_PROPERTY).property(PropertyInfo::new("place").typed("string"))
});

static CHILD_INHERITING_PROPERTY_CLASS: LazyLock<ClassInfo> = LazyLock::new(|| {
    ClassInfo::new(CHILD_INHERITING_PROPERTY).extends(&PARENT_WITH_PROPERTY_CLASS)
});

/// `new ChildInheritingProperty()`.
pub fn child_inheriting_property() -> Arc<TestObject> {
    TestObject::object(&CHILD_INHERITING_PROPERTY_CLASS, no_methods)
}

// The anonymous value object of createValueObject().

/// `new class($markingValue) { ... __toString() }`.
#[derive(Debug)]
pub struct ValueObject(pub String);

impl PhpObject for ValueObject {
    fn class(&self) -> &'static str {
        "class@anonymous\0/in/MethodMarkingStoreTest.php:1$0"
    }

    fn properties(&self) -> PhpArray {
        let mut array = PhpArray::new();
        array.insert("markingValue", Value::string(self.0.as_str()));
        array
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.0.as_str()))
    }
}

/// `$this->createValueObject($markingValue)`.
pub fn value_object(marking: &str) -> Value {
    Value::Object(Arc::new(ValueObject(marking.to_owned())))
}
