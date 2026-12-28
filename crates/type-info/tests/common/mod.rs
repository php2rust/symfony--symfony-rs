//! Fixtures and helpers shared by the tests: the fixture classes of
//! `Tests/Fixtures/` declared in the class table, and objects of them.
//! Doc comments, constants and the classes not declared by hand come
//! from `tests/data/fixtures.json` (`scripts/record.sh
//! type-info-fixtures`).
//!
//! Upstream: none

use std::error::Error;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, Once, PoisonError};

use php2rs_compatibility_tools::value::object::{EnumCase, GenericObject, StdClass};
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyStore, Type as ReflectionType,
    Visibility,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_type_info::class_table::{ClassKind, ClassSource};
use php2rs_rustfony_type_info::ty::CollectionType;
use php2rs_rustfony_type_info::type_context_factory::collect_uses;
use php2rs_rustfony_type_info::{IsList, ShapeItem, Type, TypeIdentifier, class_table};

pub type TestResult = Result<(), Box<dyn Error>>;

pub const DUMMY_ENUM: &str = "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\DummyEnum";
pub const DUMMY_BACKED_ENUM: &str =
    "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\DummyBackedEnum";
pub const TEST_CASE: &str = "PHPUnit\\Framework\\TestCase";
pub const NAMESPACE: &str = "Symfony\\Component\\TypeInfo\\Tests\\Fixtures";
pub const ABSTRACT_DUMMY: &str = "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\AbstractDummy";
pub const DUMMY: &str = "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\Dummy";
pub const DUMMY_WITH_USES: &str = "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\DummyWithUses";
pub const DUMMY_WITH_USES_WINDOWS_LINE_ENDINGS: &str =
    "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\DummyWithUsesWindowsLineEndings";
pub const DUMMY_EXTENDING_STD_CLASS: &str =
    "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\DummyExtendingStdClass";
pub const DUMMY_IN_DIFFERENT_NS: &str =
    "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\AnotherNamespace\\DummyInDifferentNs";
pub const DUMMY_BACKED_ENUM_INTERFACE: &str =
    "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\DummyBackedEnumInterface";
pub const REFLECTION_EXTRACTABLE_DUMMY: &str =
    "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\ReflectionExtractableDummy";
pub const REFLECTION_EXTRACTABLE_TRAIT: &str =
    "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\ReflectionExtractableTrait";
pub const REFLECTION_EXTRACTABLE_DUMMY_USING_TRAIT: &str =
    "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\ReflectionExtractableDummyUsingTrait";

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
        declare_fixture_classes();
        declare_recorded_fixtures();
    });
}

/// A fixture file's source facts: its name and use statements.
fn source(file: &str, contents: &str) -> ClassSource {
    ClassSource {
        file_name: Some(format!("Tests/Fixtures/{file}")),
        uses: collect_uses(contents),
        ..ClassSource::default()
    }
}

/// A file without use statements.
fn plain_source(file: &str) -> ClassSource {
    source(file, "")
}

fn property(name: &str, ty: &str) -> PropertyInfo {
    PropertyInfo::new(name).typed(ty)
}

fn method(name: &str, returns: Option<&str>, parameters: &[(&str, Option<&str>)]) -> MethodInfo {
    let mut method = MethodInfo::new(name);
    if let Some(ty) = returns {
        method = method.returns(ty);
    }
    for (name, ty) in parameters {
        let parameter = ParameterInfo::new(name);
        method = method.parameter(match ty {
            Some(ty) => parameter.typed(ty),
            None => parameter,
        });
    }
    method
}

/// `Tests/Fixtures/*.php`, as PHP reflects them.
#[expect(
    clippy::too_many_lines,
    reason = "one declaration per upstream fixture class"
)]
fn declare_fixture_classes() {
    let abstract_dummy = ClassInfo::new(ABSTRACT_DUMMY);
    class_table::declare_with_source(
        abstract_dummy.clone(),
        ClassKind::Class,
        plain_source("AbstractDummy.php"),
    );
    let dummy = ClassInfo::new(DUMMY)
        .extends(&abstract_dummy)
        .property(property("id", "int").visibility(Visibility::Private))
        .method(method("getId", Some("int"), &[]))
        .method(method("setId", Some("void"), &[("id", Some("int"))]));
    class_table::declare_with_source(dummy, ClassKind::Class, plain_source("Dummy.php"));
    class_table::declare_with_source(
        ClassInfo::new(DUMMY_EXTENDING_STD_CLASS).extends_name("stdClass"),
        ClassKind::Class,
        plain_source("DummyExtendingStdClass.php"),
    );
    class_table::declare_with_source(
        ClassInfo::new(DUMMY_IN_DIFFERENT_NS).extends(&abstract_dummy),
        ClassKind::Class,
        source(
            "AnotherNamespace/DummyInDifferentNs.php",
            "<?php\n\nnamespace Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\AnotherNamespace;\n\nuse Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\AbstractDummy;\n\nclass DummyInDifferentNs extends AbstractDummy\n{\n}\n",
        ),
    );
    for (class, file, contents) in [
        (
            DUMMY_WITH_USES,
            "DummyWithUses.php",
            include_str!("../Fixtures/DummyWithUses.php"),
        ),
        (
            DUMMY_WITH_USES_WINDOWS_LINE_ENDINGS,
            "DummyWithUsesWindowsLineEndings.php",
            include_str!("../Fixtures/DummyWithUsesWindowsLineEndings.php"),
        ),
    ] {
        let info = ClassInfo::new(class)
            .property(property("createdAt", "DateTimeInterface").visibility(Visibility::Private))
            .method(method(
                "setCreatedAt",
                Some("void"),
                &[("createdAt", Some("DateTimeImmutable"))],
            ))
            .method(method(
                "getType",
                Some("Symfony\\Component\\TypeInfo\\Type"),
                &[],
            ));
        class_table::declare_with_source(info, ClassKind::Class, source(file, contents));
    }
    class_table::declare_with_source(
        {
            let mut info = ClassInfo::new(DUMMY_BACKED_ENUM_INTERFACE);
            info.interfaces = vec!["BackedEnum".to_owned()];
            info
        },
        ClassKind::Interface,
        plain_source("DummyBackedEnumInterface.php"),
    );

    let mut extractable = ClassInfo::new(REFLECTION_EXTRACTABLE_DUMMY).extends(&abstract_dummy);
    for (name, ty) in [
        ("builtin", "int"),
        ("nullableBuiltin", "?int"),
        ("array", "array"),
        ("nullableArray", "?array"),
        ("iterable", "iterable"),
        ("nullableIterable", "?iterable"),
        ("class", DUMMY),
        ("nullableClass", &format!("?{DUMMY}")),
        ("self", "self"),
        ("nullableSelf", "?self"),
        ("parent", "parent"),
        ("nullableParent", "?parent"),
        ("enum", DUMMY_ENUM),
        ("nullableEnum", &format!("?{DUMMY_ENUM}")),
        ("backedEnum", DUMMY_BACKED_ENUM),
        ("nullableBackedEnum", &format!("?{DUMMY_BACKED_ENUM}")),
        ("backedEnumInterface", DUMMY_BACKED_ENUM_INTERFACE),
        ("union", "int|string"),
        ("intersection", "Traversable&Stringable"),
    ] {
        extractable = extractable.property(property(name, ty));
    }
    extractable = extractable
        .property(PropertyInfo::new("nothing"))
        .method(method("getBuiltin", Some("int"), &[]))
        .method(method("getSelf", Some("self"), &[]))
        .method(method("getStatic", Some("static"), &[]))
        .method(method("getNullableStatic", Some("?static"), &[]))
        .method(method("getSelfOrStatic", Some("self|static"), &[]))
        .method(method(
            "getNullableSelfOrStatic",
            Some("self|static|null"),
            &[],
        ))
        .method(method("getNothing", None, &[]))
        .method(method(
            "setBuiltin",
            Some("void"),
            &[("builtin", Some("int"))],
        ))
        .method(method("setSelf", Some("void"), &[("self", Some("self"))]))
        .method(method("setNothing", Some("void"), &[("nothing", None)]))
        .method(
            MethodInfo::new("setOptional").returns("void").parameter(
                ParameterInfo::new("optional")
                    .typed("?int")
                    .optional(Value::Null),
            ),
        );
    class_table::declare_with_source(
        extractable,
        ClassKind::Class,
        plain_source("ReflectionExtractableDummy.php"),
    );

    let trait_members = |info: ClassInfo| {
        info.property(property("self", "self"))
            .method(method("getSelf", Some("self"), &[]))
            .method(method("setSelf", Some("void"), &[("self", Some("self"))]))
    };
    class_table::declare_with_source(
        trait_members(ClassInfo::new(REFLECTION_EXTRACTABLE_TRAIT)),
        ClassKind::Trait,
        plain_source("ReflectionExtractableTrait.php"),
    );
    class_table::declare_with_source(
        trait_members(ClassInfo::new(REFLECTION_EXTRACTABLE_DUMMY_USING_TRAIT)),
        ClassKind::Class,
        ClassSource {
            traits: vec![REFLECTION_EXTRACTABLE_TRAIT.to_owned()],
            ..plain_source("ReflectionExtractableDummyUsingTrait.php")
        },
    );

    // DateTime::getTimezone(): its tentative return type.
    let mut date_time = ClassInfo::new("DateTime").internal();
    date_time.interfaces = vec!["DateTimeInterface".to_owned()];
    let date_time = date_time.method(MethodInfo::new("getTimezone"));
    class_table::declare_with_source(
        date_time,
        ClassKind::Class,
        ClassSource {
            tentative_return_types: vec![(
                "getTimezone".to_owned(),
                ReflectionType::parse("DateTimeZone|false").unwrap_or_else(|_| unreachable!()),
            )],
            ..ClassSource::default()
        },
    );
}

/// The declaration of a fixture class.
pub fn class(name: &str) -> ClassInfo {
    fixtures();
    class_table::get(name).map_or_else(|| panic!("{name} is declared"), |entry| entry.info.clone())
}

/// `new \ReflectionFunction($name)` of PHP's own `fopen()`,
/// `fclose()` and `strtoupper()`.
pub fn php_function(name: &str) -> MethodInfo {
    match name {
        "fopen" => method(
            "fopen",
            None,
            &[
                ("filename", Some("string")),
                ("mode", Some("string")),
                ("use_include_path", Some("bool")),
                ("context", None),
            ],
        ),
        "fclose" => method("fclose", Some("bool"), &[("stream", None)]),
        "strtoupper" => method("strtoupper", Some("string"), &[("string", Some("string"))]),
        _ => panic!("no fixture for {name}()"),
    }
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

/// A `\Traversable` of a test with the given entries. It counts how often
/// it is iterated, and can hold itself.
#[derive(Debug)]
pub struct Entries {
    class: &'static str,
    interface: &'static str,
    pairs: Mutex<Vec<(Value, Value)>>,
    traversals: AtomicUsize,
}

impl Entries {
    /// An object of `class`, which implements `interface` (`Iterator` or
    /// `IteratorAggregate`).
    pub fn object(
        class: &'static str,
        interface: &'static str,
        entries: Vec<(Value, Value)>,
    ) -> Value {
        Value::new_object(Self {
            class,
            interface,
            pairs: Mutex::new(entries),
            traversals: AtomicUsize::new(0),
        })
    }

    pub fn of(value: &Value) -> &Self {
        let Value::Object(object) = value else {
            panic!("an object");
        };
        object
            .as_ref()
            .downcast_ref()
            .unwrap_or_else(|| panic!("an Entries object"))
    }

    pub fn push(&self, key: Value, value: Value) {
        self.pairs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((key, value));
    }

    pub fn traversals(&self) -> usize {
        self.traversals.load(Ordering::Relaxed)
    }
}

impl PhpObject for Entries {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == self.interface || class == "Traversable"
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        self.traversals.fetch_add(1, Ordering::Relaxed);
        Some(Ok(self
            .pairs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()))
    }
}

/// Pairs of object types with one string form and another structure, for
/// `provideTypesWithTheSameStringRepresentation()`.
#[expect(
    clippy::unwrap_used,
    reason = "a test helper; a failure fails the test"
)]
pub fn object_types_with_the_same_string() -> Vec<(Type, Type)> {
    let object = || Type::object_of("ArrayObject");
    let generic = Type::generic(object(), vec![Type::int(), Type::string()]).unwrap();
    let template = |bound: Type| Type::template("T", Some(bound));
    let of_template = |bound: Type| Type::generic(object(), vec![template(bound)]).unwrap();
    vec![
        (
            generic.clone(),
            Type::Collection(CollectionType::new(generic, IsList::No).unwrap()),
        ),
        (of_template(Type::int()), of_template(Type::string())),
        (
            Type::enum_of(DUMMY_ENUM, None).unwrap(),
            Type::object_of(DUMMY_ENUM),
        ),
        (
            Type::enum_of(DUMMY_BACKED_ENUM, None).unwrap(),
            Type::object_of(DUMMY_BACKED_ENUM),
        ),
    ]
}

/// The pairs of the union and collection tests: also arrays.
#[expect(
    clippy::unwrap_used,
    reason = "a test helper; a failure fails the test"
)]
pub fn types_with_the_same_string() -> Vec<(Type, Type)> {
    fixtures();
    let generic = Type::generic(
        Type::builtin(TypeIdentifier::Array),
        vec![Type::int(), Type::string()],
    )
    .unwrap();
    let template = |bound: Type| Type::template("T", Some(bound));
    let array_of = |bound: Type| Type::array(Some(template(bound)), None, IsList::No).unwrap();
    let mut pairs = vec![
        (
            generic.clone(),
            Type::Collection(CollectionType::new(generic, IsList::No).unwrap()),
        ),
        (template(Type::int()), template(Type::string())),
        (array_of(Type::int()), array_of(Type::string())),
    ];
    pairs.extend(object_types_with_the_same_string());
    pairs
}

fn json_text(json: &serde_json::Value, key: &str) -> Option<String> {
    json[key].as_str().map(str::to_owned)
}

fn json_list<'a>(json: &'a serde_json::Value, key: &str) -> &'a [serde_json::Value] {
    json[key].as_array().map_or(&[], Vec::as_slice)
}

/// A list of `[string, string]`.
fn json_pairs(json: &serde_json::Value, key: &str) -> Vec<(String, String)> {
    json_list(json, key)
        .iter()
        .filter_map(|pair| Some((pair[0].as_str()?.to_owned(), pair[1].as_str()?.to_owned())))
        .collect()
}

fn json_doc_comments(json: &serde_json::Value, key: &str) -> Vec<(String, String)> {
    json_list(json, key)
        .iter()
        .filter_map(|m| Some((json_text(m, "name")?, json_text(m, "doc")?)))
        .collect()
}

/// The recorded fixtures: a class not declared above is declared as PHP
/// reflects it; every one gets its doc comments and constants.
#[expect(
    clippy::expect_used,
    clippy::too_many_lines,
    reason = "recorded fixture data; a failure fails the test"
)]
fn declare_recorded_fixtures() {
    let classes: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../data/fixtures.json")).expect("valid JSON");
    let by_name = |name: &str| classes.iter().find(|c| c["name"] == name);
    for class in &classes {
        let name = json_text(class, "name").expect("a class name");
        let constants = json_list(class, "constants")
            .iter()
            .map(|c| {
                (
                    c[0].as_str().expect("a constant name").to_owned(),
                    php2rs_compatibility_tools::value::vectors::decode(&c[1])
                        .expect("a recorded value"),
                )
            })
            .collect();
        if let Some(entry) = class_table::get(&name) {
            let source = ClassSource {
                method_traits: json_pairs(class, "method_traits"),
                doc_comment: json_text(class, "doc"),
                method_doc_comments: json_doc_comments(class, "methods"),
                property_doc_comments: json_doc_comments(class, "properties"),
                constants,
                ..entry.source.clone()
            };
            class_table::declare_with_source(entry.info.clone(), entry.kind, source);
            continue;
        }
        let mut info = ClassInfo::new(&name);
        let mut parent = class["parent"].as_str();
        while let Some(parent_name) = parent {
            info.parents.push(parent_name.to_owned());
            parent = by_name(parent_name).and_then(|r| r["parent"].as_str());
        }
        info.interfaces = json_list(class, "interfaces")
            .iter()
            .filter_map(|i| i.as_str().map(str::to_owned))
            .collect();
        for m in json_list(class, "methods") {
            let mut method = MethodInfo::new(m["name"].as_str().expect("a method name"));
            method.class = json_text(m, "class").expect("a declaring class");
            if m["private"] == true {
                method = method.visibility(Visibility::Private);
            }
            if let Some(ty) = m["return"].as_str() {
                method = method.returns(ty);
            }
            for p in json_list(m, "parameters") {
                let parameter = ParameterInfo::new(p["name"].as_str().expect("a parameter name"));
                method = method.parameter(match p["type"].as_str() {
                    Some(ty) => parameter.typed(ty),
                    None => parameter,
                });
            }
            info.methods.push(method);
        }
        for p in json_list(class, "properties") {
            let mut property = PropertyInfo::new(p["name"].as_str().expect("a property name"));
            property.class = json_text(p, "class").expect("a declaring class");
            if p["private"] == true {
                property = property.visibility(Visibility::Private);
            }
            if let Some(ty) = p["type"].as_str() {
                property = property.typed(ty);
            }
            info.properties.push(property);
        }
        let kind = match class["kind"].as_str() {
            Some("interface") => ClassKind::Interface,
            Some("trait") => ClassKind::Trait,
            Some("enum") => ClassKind::Enum {
                backing: class["backing"]
                    .as_str()
                    .map(|b| TypeIdentifier::from_value(b).expect("int or string")),
            },
            _ => ClassKind::Class,
        };
        let source = ClassSource {
            file_name: Some(format!(
                "Tests/Fixtures/{}",
                json_text(class, "file").expect("a file")
            )),
            uses: json_pairs(class, "uses"),
            method_traits: json_pairs(class, "method_traits"),
            traits: json_list(class, "traits")
                .iter()
                .filter_map(|t| t.as_str().map(str::to_owned))
                .collect(),
            trait_use_doc_comments: json_list(class, "trait_use_docs")
                .iter()
                .filter_map(|d| d.as_str().map(str::to_owned))
                .collect(),
            abstract_methods: json_list(class, "methods")
                .iter()
                .filter(|m| m["abstract"] == true)
                .filter_map(|m| json_text(m, "name"))
                .collect(),
            doc_comment: json_text(class, "doc"),
            method_doc_comments: json_doc_comments(class, "methods"),
            property_doc_comments: json_doc_comments(class, "properties"),
            promoted_properties: json_list(class, "properties")
                .iter()
                .filter(|p| p["promoted"].as_bool() == Some(true))
                .filter_map(|p| json_text(p, "name"))
                .collect(),
            constants,
            ..ClassSource::default()
        };
        class_table::declare_with_source(info, kind, source);
    }
}

/// Declares an anonymous class of a test (`new class {}`) with its doc
/// comment, and returns its name.
pub fn anonymous_class(name: &str, doc_comment: &str) -> String {
    fixtures();
    class_table::declare_with_source(
        ClassInfo::new(name),
        ClassKind::Class,
        ClassSource {
            file_name: Some("Tests/anonymous.php".to_owned()),
            doc_comment: Some(doc_comment.to_owned()),
            ..ClassSource::default()
        },
    );
    name.to_owned()
}
