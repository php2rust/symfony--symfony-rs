//! The data classes of the 8.2 tests, declared as PHP reflects them, with
//! their method bodies: `Fixtures/ConstructorMapping`, `TypedProperties`,
//! `WriteTargetTypedProperties` and the case classes of
//! `TypeInfoFormTypeGuesserTest`.
//!
//! Upstream: symfony/form Tests/Fixtures/ConstructorMapping/Account.php Tests/Fixtures/ConstructorMapping/OptionalArguments.php Tests/Fixtures/ConstructorMapping/PrivateReadonlyChild.php Tests/Fixtures/ConstructorMapping/PrivateReadonlyParent.php Tests/Fixtures/ConstructorMapping/ReadonlyAddress.php Tests/Fixtures/ConstructorMapping/ReadonlyChild.php Tests/Fixtures/ConstructorMapping/ReadonlyEntity.php Tests/Fixtures/ConstructorMapping/ReadonlyParent.php Tests/Fixtures/ConstructorMapping/ReadonlyPerson.php Tests/Fixtures/ConstructorMapping/ReadonlySignUp.php Tests/Fixtures/ConstructorMapping/ReadonlyWithOptionalArguments.php Tests/Fixtures/ConstructorMapping/ReadonlyWithWriteOnlyVirtual.php Tests/Fixtures/TypedProperties.php Tests/Fixtures/WriteTargetTypedProperties.php Tests/Fixtures/TypeInfoFormTypeGuesserCase.php Tests/Fixtures/TypeInfoFormTypeGuesserChildCase.php

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::LazyLock;

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, Hooks, MethodInfo, ParameterInfo, PropertyInfo, PropertyKind, Visibility, engine,
};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_php_classes::{Body, UserClass};
use symfony_type_info::TypeIdentifier;
use symfony_type_info::class_table::{self, ClassKind, ClassSource};
use symfony_validator::php::attribute;

pub const ACCOUNT: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\ConstructorMapping\\Account";
pub const OPTIONAL_ARGUMENTS: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\ConstructorMapping\\OptionalArguments";
const PRIVATE_READONLY_PARENT: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\ConstructorMapping\\PrivateReadonlyParent";
pub const PRIVATE_READONLY_CHILD: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\ConstructorMapping\\PrivateReadonlyChild";
pub const READONLY_ADDRESS: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\ConstructorMapping\\ReadonlyAddress";
const READONLY_PARENT: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\ConstructorMapping\\ReadonlyParent";
pub const READONLY_CHILD: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\ConstructorMapping\\ReadonlyChild";
pub const READONLY_ENTITY: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\ConstructorMapping\\ReadonlyEntity";
pub const READONLY_PERSON: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\ConstructorMapping\\ReadonlyPerson";
pub const READONLY_SIGN_UP: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\ConstructorMapping\\ReadonlySignUp";
pub const READONLY_WITH_OPTIONAL_ARGUMENTS: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\ConstructorMapping\\ReadonlyWithOptionalArguments";
pub const READONLY_WITH_WRITE_ONLY_VIRTUAL: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\ConstructorMapping\\ReadonlyWithWriteOnlyVirtual";
pub const TYPED_PROPERTIES: &str = "Symfony\\Component\\Form\\Tests\\Fixtures\\TypedProperties";
pub const WRITE_TARGET_TYPED_PROPERTIES: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\WriteTargetTypedProperties";
pub const TYPE_INFO_CASE: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\TypeInfoFormTypeGuesserCase";
pub const TYPE_INFO_CHILD_CASE: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\TypeInfoFormTypeGuesserChildCase";
const TYPE_INFO_CASE_DATE_TIME: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\TypeInfoFormTypeGuesserCaseDateTime";
const TYPE_INFO_CASE_ENUM: &str =
    "Symfony\\Component\\Form\\Tests\\Fixtures\\TypeInfoFormTypeGuesserCaseEnum";

/// Declares a class for the class runtime and for reflection.
pub fn declare(class: UserClass, promoted: &[&str]) {
    declare_with(
        class,
        ClassSource {
            promoted_properties: promoted.iter().map(|name| (*name).to_owned()).collect(),
            ..ClassSource::default()
        },
    );
}

/// [`declare`] with what reflection knows besides the class description.
fn declare_with(class: UserClass, source: ClassSource) {
    let promoted: Vec<&str> = source
        .promoted_properties
        .iter()
        .map(String::as_str)
        .collect();
    let class = class.promoted(&promoted);
    class_table::declare_with_source(
        class.info.clone(),
        ClassKind::Class,
        ClassSource {
            is_abstract: class.is_abstract,
            ..source
        },
    );
    symfony_php_classes::declare(class);
}

/// `new $class(...$arguments)`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the arguments are written at the call"
)]
pub fn new(class: &str, arguments: PhpArray) -> Value {
    LazyLock::force(&DECLARED);
    let arguments: Vec<Value> = arguments.values().cloned().collect();
    match symfony_php_classes::new_instance(class, &arguments) {
        Ok(object) => Value::Object(object),
        Err(thrown) => panic!("new {class}: {thrown:?}"),
    }
}

/// `$object->$name`.
#[track_caller]
pub fn get(object: &Value, name: &str) -> Value {
    let object = object.as_object().expect("an object");
    engine::read_property(object, name).unwrap_or_else(|thrown| panic!("{name}: {thrown:?}"))
}

/// `$object->$name = $value`.
#[track_caller]
pub fn set(object: &Value, name: &str, value: impl Into<Value>) {
    let object = object.as_object().expect("an object");
    if let Err(thrown) = engine::write_property(object, name, value.into()) {
        panic!("{name}: {thrown:?}");
    }
}

/// `$object->$method()`.
#[track_caller]
pub fn call(object: &Value, method: &str) -> Value {
    let object = object.as_object().expect("an object");
    engine::call(object, method, &[]).unwrap_or_else(|thrown| panic!("{method}: {thrown:?}"))
}

/// `assertEquals()` on objects of these classes: their class and the
/// values of all their properties.
#[track_caller]
pub fn assert_object_equals(expected: &Value, actual: &Value) {
    assert!(
        object_equals(expected, actual),
        "expected {expected:?}, got {actual:?}"
    );
}

fn object_equals(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Object(a), Value::Object(b)) if symfony_php_classes::class_exists(a.class()) => {
            let (a_vars, b_vars) = (
                symfony_php_classes::object_vars(a),
                symfony_php_classes::object_vars(b),
            );
            a.class() == b.class()
                && a_vars.len() == b_vars.len()
                && a_vars
                    .iter()
                    .all(|(name, a)| b_vars.get(name).is_some_and(|b| object_equals(a, b)))
        }
        _ => crate::common::equals(expected, actual),
    }
}

/// A property with a type and a default value.
fn typed(name: &str, ty: &str, default: impl Into<Value>) -> PropertyInfo {
    PropertyInfo::new(name)
        .typed(ty)
        .default_value(default.into())
}

/// `public readonly $ty $name`, as a promoted property.
fn readonly(name: &str, ty: &str) -> PropertyInfo {
    PropertyInfo::new(name)
        .typed(ty)
        .kind(PropertyKind::Readonly)
}

fn parameter(name: &str, ty: &str) -> ParameterInfo {
    ParameterInfo::new(name).typed(ty)
}

fn constructor(parameters: impl IntoIterator<Item = ParameterInfo>) -> MethodInfo {
    parameters
        .into_iter()
        .fold(MethodInfo::new("__construct"), MethodInfo::parameter)
}

/// The body of a constructor that only promotes its parameters.
fn promoting() -> Body {
    Body::rust(|_, _| Ok(Value::Null))
}

/// `return $this->$property;`.
fn getter(property: &'static str) -> Body {
    Body::rust(move |this, _| this.get(property))
}

/// `$this->$property = $value;`.
fn setter(property: &'static str) -> Body {
    Body::rust(move |this, arguments| {
        this.set(property, arguments.first().cloned().unwrap_or_default())?;
        Ok(Value::Null)
    })
}

/// `$this->$property = $value ?? '';`.
fn setter_or_empty(property: &'static str) -> Body {
    Body::rust(move |this, arguments| {
        let value = arguments.first().filter(|value| !value.is_null());
        this.set(property, value.cloned().unwrap_or_else(|| Value::from("")))?;
        Ok(Value::Null)
    })
}

static DECLARED: LazyLock<()> = LazyLock::new(|| {
    declare_mutable_classes();
    declare_readonly_classes();
    declare_readonly_with_optional_arguments();
    declare_child_classes();
    declare_typed_properties();
    declare_write_targets();
    declare_type_info_cases();
});

/// Declares the classes of this file: PHP's autoloader.
pub fn load() {
    LazyLock::force(&DECLARED);
}

fn declare_mutable_classes() {
    declare(
        UserClass::new(
            ClassInfo::new(ACCOUNT)
                .property(
                    PropertyInfo::new("username")
                        .typed("string")
                        .visibility(Visibility::Private),
                )
                .method(constructor([parameter("username", "string")]))
                .method(MethodInfo::new("getUsername").returns("string")),
        )
        .body("__construct", setter("username"))
        .body("getUsername", getter("username")),
        &[],
    );
    declare(
        UserClass::new(
            ClassInfo::new(OPTIONAL_ARGUMENTS)
                .property(
                    PropertyInfo::new("name")
                        .typed("string")
                        .visibility(Visibility::Private),
                )
                .method(constructor([
                    parameter("name", "string").optional(Value::from(""))
                ]))
                .method(MethodInfo::new("getName").returns("string"))
                .method(
                    MethodInfo::new("setName")
                        .parameter(parameter("name", "string"))
                        .returns("void"),
                ),
        )
        .body("__construct", promoting())
        .body("getName", getter("name"))
        .body("setName", set_upper_case_name()),
        &["name"],
    );
}

/// `$this->name = strtoupper($name);`.
fn set_upper_case_name() -> Body {
    Body::rust(|this, arguments| {
        let name = arguments.first().and_then(Value::to_php_string);
        let name = name.map_or_default(|name| name.as_bytes().to_ascii_uppercase());
        this.set("name", Value::String(name.into()))?;
        Ok(Value::Null)
    })
}

/// `ReadonlyWithOptionalArguments`; its `$tags` is an `\ArrayObject`
/// upstream, and an array here.
fn declare_readonly_with_optional_arguments() {
    let private = |name: &str, ty: &str| {
        PropertyInfo::new(name)
            .typed(ty)
            .visibility(Visibility::Private)
    };
    let tag_method = |name: &str| {
        MethodInfo::new(name)
            .parameter(parameter("tag", "string"))
            .returns("void")
    };
    let tags = |this: &Value| match this {
        Value::Array(tags) => tags.clone(),
        _ => PhpArray::new(),
    };
    declare(
        UserClass::new(
            ClassInfo::new(READONLY_WITH_OPTIONAL_ARGUMENTS)
                .property(readonly("reference", "string"))
                .property(private("tags", "array"))
                .property(private("name", "string"))
                .method(constructor([
                    parameter("reference", "string").optional(Value::from("")),
                    parameter("tags", "array").optional(Value::from(PhpArray::new())),
                    parameter("name", "string").optional(Value::from("")),
                ]))
                .method(MethodInfo::new("getTags").returns("array"))
                .method(tag_method("addTag"))
                .method(tag_method("removeTag"))
                .method(MethodInfo::new("getName").returns("string"))
                .method(
                    MethodInfo::new("setName")
                        .parameter(parameter("name", "string"))
                        .returns("void"),
                ),
        )
        .body("__construct", promoting())
        .body("getTags", getter("tags"))
        .body(
            "addTag",
            Body::rust(move |this, arguments| {
                let mut all = tags(&this.get("tags")?);
                all.push(arguments.first().cloned().unwrap_or_default())
                    .expect("a free key");
                this.set("tags", Value::Array(all))?;
                Ok(Value::Null)
            }),
        )
        .body(
            "removeTag",
            Body::rust(move |this, arguments| {
                let tag = arguments.first().cloned().unwrap_or_default();
                let all = tags(&this.get("tags")?);
                let kept = all.values().filter(|other| **other != tag).cloned();
                this.set("tags", Value::Array(PhpArray::list(kept)))?;
                Ok(Value::Null)
            }),
        )
        .body("getName", getter("name"))
        .body("setName", set_upper_case_name()),
        &["reference", "tags", "name"],
    );
}

fn declare_readonly_classes() {
    declare(
        UserClass::new(
            ClassInfo::new(READONLY_ADDRESS)
                .property(readonly("city", "string"))
                .property(readonly("zipCode", "string"))
                .method(constructor([
                    parameter("city", "string"),
                    parameter("zipCode", "string").optional(Value::from("")),
                ])),
        )
        .body("__construct", promoting()),
        &["city", "zipCode"],
    );
    let address = format!("?{READONLY_ADDRESS}");
    declare(
        UserClass::new(
            ClassInfo::new(READONLY_PERSON)
                .property(readonly("name", "string"))
                .property(readonly("birthDate", "?DateTimeImmutable"))
                .property(readonly("tags", "array"))
                .property(readonly("address", &address))
                .method(constructor([
                    parameter("name", "string"),
                    parameter("birthDate", "?DateTimeImmutable").optional(Value::Null),
                    parameter("tags", "array").optional(Value::from(PhpArray::new())),
                    parameter("address", &address).optional(Value::Null),
                ])),
        )
        .body("__construct", promoting()),
        &["name", "birthDate", "tags", "address"],
    );
    declare(
        UserClass::new(
            ClassInfo::new(READONLY_ENTITY)
                .property(typed("id", "?int", Value::Null).visibility(Visibility::Private))
                .property(readonly("name", "string"))
                .method(constructor([parameter("name", "string")]))
                .method(MethodInfo::new("getId").returns("?int")),
        )
        .body("__construct", promoting())
        .body("getId", getter("id")),
        &["name"],
    );
    declare(
        UserClass::new(
            ClassInfo::new(READONLY_SIGN_UP)
                .property(readonly("email", "string"))
                .property(readonly("birthDate", "DateTimeImmutable"))
                .method(constructor([
                    parameter("email", "string"),
                    parameter("birthDate", "DateTimeImmutable"),
                ])),
        )
        .body("__construct", promoting()),
        &["email", "birthDate"],
    );
    attribute::declare(
        READONLY_SIGN_UP,
        attribute::ClassAttributes {
            properties: vec![(
                "email".to_owned(),
                vec![attribute::Attribute::new(
                    "Symfony\\Component\\Validator\\Constraints\\NotBlank",
                )],
            )],
            ..attribute::ClassAttributes::default()
        },
    );
    declare(
        UserClass::new(
            ClassInfo::new(READONLY_WITH_WRITE_ONLY_VIRTUAL)
                .property(readonly("name", "string"))
                .property(
                    PropertyInfo::new("secret")
                        .typed("string")
                        .kind(PropertyKind::Virtual)
                        .hooks(Hooks::Set),
                )
                .method(constructor([
                    parameter("name", "string"),
                    parameter("secret", "string").optional(Value::from("")),
                ])),
        )
        .body("__construct", promoting())
        .hook("secret", true, Body::rust(|_, _| Ok(Value::Null))),
        &["name", "secret"],
    );
}

fn declare_child_classes() {
    let parent = ClassInfo::new(READONLY_PARENT)
        .property(readonly("id", "string"))
        .method(constructor([parameter("id", "string")]));
    let child = ClassInfo::new(READONLY_CHILD)
        .extends(&parent)
        .property(readonly("name", "string"))
        .method(constructor([
            parameter("name", "string"),
            parameter("id", "string").optional(Value::from("default")),
        ]));
    declare(
        UserClass::new(parent)
            .abstract_class()
            .body("__construct", promoting()),
        &["id"],
    );
    declare(
        UserClass::new(child).body(
            "__construct",
            Body::rust(|this, arguments| {
                this.parent(
                    "__construct",
                    &[arguments.get(1).cloned().unwrap_or_default()],
                )
            }),
        ),
        &["name"],
    );

    let parent = ClassInfo::new(PRIVATE_READONLY_PARENT)
        .property(readonly("code", "string").visibility(Visibility::Private))
        .method(constructor([parameter("code", "string")]))
        .method(MethodInfo::new("getCode").returns("string"));
    let child = ClassInfo::new(PRIVATE_READONLY_CHILD).extends(&parent);
    declare(
        UserClass::new(parent)
            .abstract_class()
            .body("__construct", promoting())
            .body("getCode", getter("code")),
        &["code"],
    );
    declare(UserClass::new(child), &[]);
}

fn declare_typed_properties() {
    declare(
        UserClass::new(
            ClassInfo::new(TYPED_PROPERTIES)
                .property(typed("name", "string", ""))
                .property(typed("nickname", "?string", Value::Null))
                .property(typed("age", "int", 0_i64))
                .property(typed("height", "float", 0.0))
                .property(typed("active", "bool", false))
                .property(typed("tags", "array", PhpArray::new()))
                .property(typed("extra", "mixed", Value::Null))
                .property(typed("identifier", "string|int", ""))
                .property(typed("slug", "string", "").visibility(Visibility::Private))
                .method(MethodInfo::new("getSlug").returns("string"))
                .method(
                    MethodInfo::new("setSlug")
                        .parameter(parameter("slug", "?string"))
                        .returns("void"),
                ),
        )
        .body("getSlug", getter("slug"))
        .body("setSlug", setter_or_empty("slug")),
        &[],
    );
}

fn declare_write_targets() {
    let set_comment = MethodInfo::new("$comment::set").parameter(parameter("value", "?string"));
    let info = ClassInfo::new(WRITE_TARGET_TYPED_PROPERTIES)
        .property(typed("qty", "?int", Value::Null))
        .property(typed("name", "?string", Value::Null))
        .property(typed("label", "string", ""))
        // `string`: the engine checks a value against the property's type
        // before the set hook, which takes `?string`
        .property(typed("comment", "?string", "").hooks(Hooks::Set))
        .property(typed("heading", "string", "foo"))
        .property(typed("slug", "string", "").set_visibility(Visibility::Private))
        .property(typed("tone", "string", "").set_visibility(Visibility::Protected))
        .property(readonly("ref", "string"))
        .property(
            PropertyInfo::new("alias")
                .typed("string")
                .kind(PropertyKind::Virtual)
                .hooks(Hooks::Get),
        )
        .property(typed("title", "?string", Value::Null).visibility(Visibility::Private))
        .property(typed("thing", "?string", Value::Null).visibility(Visibility::Private))
        .property(typed("stock", "?int", Value::Null).visibility(Visibility::Private))
        .method(constructor([
            parameter("qty", "int").optional(Value::Int(0))
        ]))
        .method(MethodInfo::new("getName").returns("string"))
        .method(
            MethodInfo::new("setLabel")
                .parameter(parameter("label", "?string"))
                .returns("void"),
        )
        .method(MethodInfo::new("getTitle").returns("?string"))
        .method(
            MethodInfo::new("setTitle")
                .parameter(parameter("title", "string"))
                .returns("void"),
        )
        .method(MethodInfo::new("getStock").returns("?int"))
        .method(
            MethodInfo::new("setStock")
                .parameter(parameter("stock", "int"))
                .returns("void"),
        )
        .method(MethodInfo::new("getThing").returns("?string"))
        .method(
            MethodInfo::new("setThing")
                .visibility(Visibility::Private)
                .parameter(parameter("thing", "string"))
                .returns("void"),
        );
    declare_with(
        UserClass::new(info)
            .body(
                "__construct",
                Body::rust(|this, arguments| {
                    this.set("qty", arguments.first().cloned().unwrap_or_default())?;
                    this.set("ref", Value::from("bar"))?;
                    Ok(Value::Null)
                }),
            )
            .hook(
                "comment",
                true,
                Body::rust(|this, arguments| {
                    let value = arguments.first().filter(|value| !value.is_null());
                    this.set(
                        "comment",
                        value.cloned().unwrap_or_else(|| Value::from("none")),
                    )?;
                    Ok(Value::Null)
                }),
            )
            .hook("alias", false, getter("heading"))
            .body(
                "getName",
                Body::rust(|this, _| {
                    let name = this.get("name")?;
                    Ok(if name.is_null() {
                        Value::from("")
                    } else {
                        name
                    })
                }),
            )
            .body("setLabel", setter_or_empty("label"))
            .body("getTitle", getter("title"))
            .body("setTitle", setter("title"))
            .body("getStock", getter("stock"))
            .body("setStock", setter("stock"))
            .body("getThing", getter("thing"))
            .body("setThing", setter("thing")),
        ClassSource {
            set_hooks: vec![("comment".to_owned(), set_comment)],
            ..ClassSource::default()
        },
    );
}

fn declare_type_info_cases() {
    let case = [
        ("mixed", "mixed"),
        ("string", "string"),
        ("nullableString", "?string"),
        ("int", "int"),
        ("nullableInt", "?int"),
        ("float", "float"),
        ("bool", "bool"),
        ("nullableBool", "?bool"),
        ("dateTimeInterface", "DateTimeInterface"),
        ("dateTime", "DateTime"),
        ("dateTimeImmutable", "?DateTimeImmutable"),
        ("datePoint", "Symfony\\Component\\Clock\\DatePoint"),
        ("dateTimeSubclass", TYPE_INFO_CASE_DATE_TIME),
        ("dateInterval", "DateInterval"),
        ("union", "int|float"),
        ("array", "array"),
        ("enum", TYPE_INFO_CASE_ENUM),
    ]
    .into_iter()
    .fold(
        ClassInfo::new(TYPE_INFO_CASE).property(PropertyInfo::new("untyped")),
        |case, (name, ty)| case.property(PropertyInfo::new(name).typed(ty)),
    )
    .property(
        PropertyInfo::new("privateInt")
            .typed("?int")
            .visibility(Visibility::Private),
    );
    let child = ClassInfo::new(TYPE_INFO_CHILD_CASE).extends(&case);

    class_table::declare_class(
        ClassInfo::new(TYPE_INFO_CASE_DATE_TIME)
            .extends_name("DateTimeImmutable")
            .implements("DateTimeInterface"),
    );
    class_table::declare_enum(TYPE_INFO_CASE_ENUM, Some(TypeIdentifier::String), &[]);
    declare(UserClass::new(case), &[]);
    declare(UserClass::new(child), &[]);
}
