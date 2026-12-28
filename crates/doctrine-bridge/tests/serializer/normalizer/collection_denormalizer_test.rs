//! Port of `CollectionDenormalizerTest`, with the classes of its file.
//!
//! Upstream: symfony/doctrine-bridge Tests/Serializer/Normalizer/CollectionDenormalizerTest.php

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, Visibility,
};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_doctrine_bridge::serializer::normalizer::CollectionDenormalizer;
use php2rust_doctrine_collections::object::{ARRAY_COLLECTION, ArrayCollectionObject};
use rstest::rstest;
use symfony_object_mapper::php::{Body, This, UserClass};
use symfony_property_info::extractor::{PhpDocExtractor, PhpStanExtractor, ReflectionExtractor};
use symfony_property_info::{PropertyInfoExtractor, PropertyTypeExtractor, TypeValue};
use symfony_serializer::normalizer::abstract_normalizer::OBJECT_TO_POPULATE;
use symfony_serializer::normalizer::abstract_object_normalizer::DEEP_OBJECT_TO_POPULATE;
use symfony_serializer::normalizer::{
    ArrayDenormalizer, COLLECT_DENORMALIZATION_ERRORS, DenormalizerInterface, ObjectNormalizer,
    ObjectNormalizerArgs,
};
use symfony_serializer::{Error, Result, Serializer, php};
use symfony_type_info::Type;
use symfony_type_info::class_table::{self, ClassKind, ClassSource};

use crate::user_classes::{new, read, with_constructor, with_promoted};

const COLLECTION: &str = "Doctrine\\Common\\Collections\\Collection";
const NOT_NORMALIZABLE: &str =
    "Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException";
const INVALID_ARGUMENT: &str =
    "Symfony\\Component\\Serializer\\Exception\\InvalidArgumentException";

/// A class of the test file.
fn class(short: &str) -> String {
    format!("Symfony\\Bridge\\Doctrine\\Tests\\Serializer\\Normalizer\\{short}")
}

// --- The classes ---

/// A child class of `ArrayCollection` without members of its own.
#[derive(Debug)]
struct CollectionChild {
    class: String,
    inner: Arc<ArrayCollectionObject>,
}

impl PhpObject for CollectionChild {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        self.inner.properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case(ARRAY_COLLECTION) || self.inner.instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        self.inner.methods()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        self.inner.call_method(name, arguments)
    }
}

/// `new ArrayCollection()`.
fn empty_collection() -> Value {
    ArrayCollectionObject::value(PhpArray::new())
}

/// Declares `class` for the serializer, with what PHP reads from its
/// source.
fn declare_class(user: UserClass, source: ClassSource) {
    let user = symfony_object_mapper::php::declare(user);
    let name = user.info.name.clone();
    class_table::declare_with_source(user.info.clone(), ClassKind::Class, source);
    let instance = name.clone();
    php::register_class(
        &name,
        Arc::new(move || {
            symfony_object_mapper::php::new_instance_without_constructor(&instance)
                .expect("a declared class")
        }),
    );
}

/// The source of the test file: its use statements, and the doc comments
/// of the class's properties and methods.
fn source(properties: &[(&str, &str)], methods: &[(&str, &str)]) -> ClassSource {
    let owned = |comments: &[(&str, &str)]| {
        comments
            .iter()
            .map(|(name, comment)| ((*name).to_owned(), (*comment).to_owned()))
            .collect()
    };
    ClassSource {
        file_name: Some("CollectionDenormalizerTest.php".to_owned()),
        uses: vec![
            ("ArrayCollection".to_owned(), ARRAY_COLLECTION.to_owned()),
            ("Collection".to_owned(), COLLECTION.to_owned()),
        ],
        property_doc_comments: owned(properties),
        method_doc_comments: owned(methods),
        ..ClassSource::default()
    }
}

/// `$this->$list[] = $entry`.
fn push(this: &This<'_>, list: &str, entry: Value) -> std::result::Result<(), Thrown> {
    let Value::Array(mut entries) = this.get(list)? else {
        return Ok(());
    };
    entries.push(entry).expect("a free index");
    this.set(list, Value::Array(entries))
}

/// `$this->items->$method($item)`.
fn call_items(this: &This<'_>, method: &str, item: &Value) -> std::result::Result<Value, Thrown> {
    let items = this.get("items")?;
    items
        .as_object()
        .and_then(|items| items.call_method(method, std::slice::from_ref(item)))
        .expect("a collection")
}

/// The constructor, `getItems()`, `addItem()` and `removeItem()` of an
/// owner of a private `$items`; `calls` says if it has `$calls`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "one flag per kind of class"
)]
fn owner(short: &str, typed: bool, calls: bool) -> UserClass {
    let item = || ParameterInfo::new("item").typed(&class("DummyItem"));
    let mut items = PropertyInfo::new("items").visibility(Visibility::Private);
    if typed {
        items = items.typed(COLLECTION);
    }
    let mut info = ClassInfo::new(&class(short));
    if calls {
        info = info.property(
            PropertyInfo::new("calls")
                .typed("array")
                .default_value(Value::Array(PhpArray::new())),
        );
    }
    let info = info
        .property(items)
        .method(MethodInfo::new("getItems").returns(COLLECTION))
        .method(MethodInfo::new("addItem").parameter(item()).returns("void"))
        .method(
            MethodInfo::new("removeItem")
                .parameter(item())
                .returns("void"),
        );
    let change = move |method: &'static str, label: &'static str| {
        Body::rust(move |this, arguments| {
            if calls {
                let value = read(&arguments[0], "value").to_php_string().expect("text");
                push(this, "calls", Value::from(format!("{label} {value}")))?;
            }
            call_items(this, method, &arguments[0])?;
            Ok(Value::Null)
        })
    };
    with_constructor(
        info,
        Vec::new(),
        Body::rust(|this, _| {
            this.set("items", empty_collection())?;
            Ok(Value::Null)
        }),
    )
    .body("getItems", Body::rust(|this, _| this.get("items")))
    .body("addItem", change("add", "add"))
    .body("removeItem", change("removeElement", "remove"))
}

/// Declares the classes of the test file.
#[expect(clippy::too_many_lines, reason = "one declaration per class")]
fn declare() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // declares ArrayCollection and its interfaces
        let _ = CollectionDenormalizer::new();

        declare_class(
            with_promoted(
                ClassInfo::new(&class("DummyItem"))
                    .property(PropertyInfo::new("value").typed("?string")),
                vec![
                    ParameterInfo::new("value")
                        .typed("?string")
                        .optional(Value::Null),
                ],
            ),
            source(&[], &[]),
        );
        for (short, property) in [("DummyCircle", "radius"), ("DummySquare", "side")] {
            declare_class(
                with_promoted(
                    ClassInfo::new(&class(short))
                        .property(PropertyInfo::new(property).typed("int")),
                    vec![ParameterInfo::new(property).typed("int")],
                ),
                source(&[], &[]),
            );
        }

        class_table::declare_class(
            ClassInfo::new(&class("DummyCollection")).extends(
                &class_table::get(ARRAY_COLLECTION)
                    .expect("ArrayCollection")
                    .info,
            ),
        );
        php::register_class(
            &class("DummyCollection"),
            Arc::new(|| -> Object {
                Arc::new(CollectionChild {
                    class: class("DummyCollection"),
                    inner: ArrayCollectionObject::new(PhpArray::new()),
                })
            }),
        );
        class_table::declare_interface(&class("DummyCollectionInterface"), &[COLLECTION]);
        class_table::declare_with_source(
            ClassInfo::new(&class("AbstractCollection")).extends(
                &class_table::get(ARRAY_COLLECTION)
                    .expect("ArrayCollection")
                    .info,
            ),
            ClassKind::Class,
            ClassSource {
                is_abstract: true,
                ..ClassSource::default()
            },
        );
        class_table::declare_class(
            ClassInfo::new(&class("CollectionWithRequiredConstructorArgument"))
                .extends_name(ARRAY_COLLECTION)
                .method(
                    MethodInfo::new("__construct")
                        .parameter(ParameterInfo::new("required").typed("string")),
                ),
        );

        declare_class(
            with_constructor(
                ClassInfo::new(&class("DummyOwner"))
                    .property(PropertyInfo::new("items").typed(COLLECTION)),
                Vec::new(),
                Body::rust(|this, _| {
                    this.set("items", empty_collection())?;
                    Ok(Value::Null)
                }),
            ),
            source(&[("items", "/** @var Collection<int, DummyItem> */")], &[]),
        );
        declare_class(
            owner("DummyOwnerWithAdder", true, true),
            source(
                &[("items", "/** @var Collection<int, DummyItem> */")],
                &[("getItems", "/** @return Collection<int, DummyItem> */")],
            ),
        );
        for (short, property, comment) in [
            (
                "DummyOwnerOfNumbers",
                "numbers",
                "/** @var Collection<int, int> */",
            ),
            (
                "DummyOwnerOfGroups",
                "groups",
                "/** @var Collection<int, Collection<int, DummyItem>> */",
            ),
            (
                "DummyOwnerOfShapes",
                "shapes",
                "/** @var Collection<int, DummyCircle|DummySquare> */",
            ),
        ] {
            declare_class(
                UserClass::new(
                    ClassInfo::new(&class(short))
                        .property(PropertyInfo::new(property).typed(COLLECTION)),
                ),
                source(&[(property, comment)], &[]),
            );
        }
        declare_class(
            owner("LegacyDummyOwner", false, false),
            source(
                &[],
                &[(
                    "getItems",
                    "/**\n     * @return Collection|DummyItem[]\n     */",
                )],
            ),
        );
    });
}

// --- Helpers ---

/// `new DummyItem($value)`.
fn item(value: &str) -> Value {
    Value::Object(new(&class("DummyItem"), &[Value::from(value)]))
}

/// `['value_type' => $type]`.
fn value_type(ty: Type) -> PhpArray {
    php_array!["value_type" => Value::new_object(TypeValue(ty))]
}

/// `Type::object(DummyItem::class)`.
fn item_type() -> Type {
    Type::object_of(&class("DummyItem"))
}

/// `$collection->toArray()`.
fn to_array(collection: &Value) -> PhpArray {
    let array = collection
        .as_object()
        .and_then(|collection| collection.call_method("toArray", &[]))
        .expect("a collection")
        .unwrap();
    array.as_array().expect("an array").clone()
}

/// `array_map(static fn (DummyItem $item) => $item->value,
/// $collection->toArray())`, the items being `DummyItem` objects.
fn item_values(collection: &Value) -> Vec<Value> {
    to_array(collection)
        .values()
        .map(|item| {
            assert_eq!(class("DummyItem"), item.debug_type());
            read(item, "value")
        })
        .collect()
}

fn type_extractor(phpstan: bool) -> Arc<dyn PropertyTypeExtractor> {
    let comments: Arc<dyn PropertyTypeExtractor> = if phpstan {
        Arc::new(PhpStanExtractor::default())
    } else {
        Arc::new(PhpDocExtractor::default())
    };
    Arc::new(PropertyInfoExtractor::new(
        vec![],
        vec![comments, Arc::new(ReflectionExtractor::default())],
        vec![],
        vec![],
        vec![],
    ))
}

/// `new Serializer([$collections, new ArrayDenormalizer(), new
/// ObjectNormalizer(null, null, null, $typeExtractor)])`.
fn serializer(
    collections: CollectionDenormalizer,
    type_extractor: Option<Arc<dyn PropertyTypeExtractor>>,
) -> Arc<Serializer> {
    let objects = ObjectNormalizer::new(ObjectNormalizerArgs {
        property_type_extractor: type_extractor,
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    Serializer::new(
        vec![
            Arc::new(collections),
            Arc::new(ArrayDenormalizer::default()),
            Arc::new(objects),
        ],
        Vec::new(),
        PhpArray::new(),
    )
    .unwrap()
}

/// `$this->createSerializer()`.
fn create_serializer() -> Arc<Serializer> {
    declare();
    serializer(CollectionDenormalizer::new(), Some(type_extractor(false)))
}

/// `$this->createSerializer()->denormalize($data, Collection::class,
/// 'json', $context)`.
fn denormalize(data: PhpArray, context: &PhpArray) -> Result<Value> {
    create_serializer().denormalize(Value::Array(data), COLLECTION, Some("json"), context)
}

/// `$this->createSerializer()->denormalize($data, $class::class)`.
fn denormalize_owner(short: &str, data: PhpArray) -> Value {
    create_serializer()
        .denormalize(Value::Array(data), &class(short), None, &PhpArray::new())
        .unwrap()
}

#[track_caller]
fn assert_error(class: &str, result: Result<Value>) -> Error {
    let error = result.expect_err("an exception");
    assert!(error.is_a(class), "{error:?}");
    error
}

// --- Tests ---

/// `$normalizer->supportsDenormalization([], $class, null, $context)`.
fn supports(ty: &str, context: &PhpArray) -> bool {
    declare();
    CollectionDenormalizer::new()
        .supports_denormalization(&Value::Array(PhpArray::new()), ty, None, context)
        .unwrap()
}

#[test]
fn testSupportsDoctrineCollections() {
    let context = value_type(Type::string());
    assert_eq!(
        [true, true, false, false],
        [
            supports(COLLECTION, &context),
            supports(ARRAY_COLLECTION, &context),
            supports("stdClass", &context),
            supports(&class("DummyCollectionInterface"), &context),
        ]
    );
}

#[test]
fn testDoesNotSupportCollectionsWithoutElementType() {
    assert_eq!(
        [false, false],
        [
            supports(COLLECTION, &PhpArray::new()),
            supports(COLLECTION, &value_type(Type::mixed())),
        ]
    );
}

#[test]
fn testDoesNotSupportCollectionsThatCannotBeInstantiated() {
    let context = value_type(Type::string());
    assert_eq!(
        [false, false],
        [
            supports(&class("AbstractCollection"), &context),
            supports(
                &class("CollectionWithRequiredConstructorArgument"),
                &context
            ),
        ]
    );
}

#[test]
fn testConstructorRejectsClassesThatAreNotDoctrineCollections() {
    let error = CollectionDenormalizer::with_collection_class("ArrayObject").unwrap_err();
    assert!(error.is_a(INVALID_ARGUMENT), "{error:?}");
}

#[test]
fn testDenormalizeRejectsNonArrayData() {
    assert_error(
        NOT_NORMALIZABLE,
        CollectionDenormalizer::new().denormalize(
            Value::from("not an array"),
            COLLECTION,
            None,
            &PhpArray::new(),
        ),
    );
}

#[test]
fn testDenormalizeUsesArrayCollectionForTheCollectionInterface() {
    let data = php_array![php_array!["value" => "foo"], php_array!["value" => "bar"]];
    let collection = denormalize(data, &value_type(item_type())).unwrap();

    assert_eq!(
        (
            ARRAY_COLLECTION.to_owned(),
            vec![Value::from("foo"), Value::from("bar")]
        ),
        (collection.debug_type(), item_values(&collection))
    );
}

#[test]
fn testDenormalizeUsesTheRequestedConcreteCollectionClass() {
    let collection = create_serializer()
        .denormalize(
            Value::from(php_array![php_array!["value" => "foo"]]),
            &class("DummyCollection"),
            Some("json"),
            &value_type(item_type()),
        )
        .unwrap();

    assert_eq!(
        (class("DummyCollection"), vec![Value::from("foo")]),
        (collection.debug_type(), item_values(&collection))
    );
}

#[test]
fn testDenormalizeUsesTheConfiguredDefaultCollectionClass() {
    declare();
    let collections =
        CollectionDenormalizer::with_collection_class(&class("DummyCollection")).unwrap();

    let collection = serializer(collections, None)
        .denormalize(
            Value::from(php_array!["a" => "b"]),
            COLLECTION,
            None,
            &value_type(Type::string()),
        )
        .unwrap();

    assert_eq!(
        (class("DummyCollection"), php_array!["a" => "b"]),
        (collection.debug_type(), to_array(&collection))
    );
}

#[test]
fn testDenormalizeKeepsScalarElements() {
    let collection = denormalize(php_array!["a", "b"], &value_type(Type::string())).unwrap();

    assert_eq!(
        (ARRAY_COLLECTION.to_owned(), php_array!["a", "b"]),
        (collection.debug_type(), to_array(&collection))
    );
}

#[test]
fn testDenormalizeRejectsElementsOfAnotherScalarType() {
    let error = assert_error(
        NOT_NORMALIZABLE,
        denormalize(php_array!["a", 1], &value_type(Type::string())),
    );
    assert_eq!(
        "The type of the element \"1\" must be \"string\" (\"int\" given).",
        error.message
    );
}

#[test]
fn testDenormalizeKeepsTheElementsTheSerializerAlreadyDenormalized() {
    declare();
    let item = item("foo");

    let collection = denormalize(php_array![item.clone()], &value_type(item_type())).unwrap();

    let expected = Value::from(php_array![item]);
    assert!(Value::Array(to_array(&collection)).identical(&expected));
}

#[test]
fn testDenormalizeKeepsNullElementsWhenTheElementTypeIsNullable() {
    let ty = Type::nullable(item_type()).unwrap();
    let data = php_array![php_array!["value" => "foo"], Value::Null];
    let collection = denormalize(data, &value_type(ty)).unwrap();

    let items = to_array(&collection);
    assert_eq!(
        (
            ARRAY_COLLECTION.to_owned(),
            Some(class("DummyItem")),
            Some(&Value::Null)
        ),
        (
            collection.debug_type(),
            items.get(&0.into()).map(Value::debug_type),
            items.get(&1.into())
        )
    );
}

#[test]
fn testDenormalizeDoesNotWriteIntoTheCollectionToPopulate() {
    declare();
    let before = item("before");
    let existing = ArrayCollectionObject::value(php_array![before.clone()]);
    let mut context = value_type(item_type());
    context.insert(OBJECT_TO_POPULATE, existing.clone());

    let collection = denormalize(php_array![php_array!["value" => "after"]], &context).unwrap();

    assert!(!existing.identical(&collection));
    let kept = Value::from(php_array![before.clone()]);
    assert!(Value::Array(to_array(&existing)).identical(&kept));
    assert_eq!(
        (Value::from("before"), vec![Value::from("after")]),
        (read(&before, "value"), item_values(&collection))
    );
}

#[test]
fn testDenormalizeRejectsAnInvalidKeyType() {
    let mut context = value_type(Type::string());
    context.insert("key_type", Value::new_object(TypeValue(Type::int())));

    assert_error(
        NOT_NORMALIZABLE,
        denormalize(php_array!["foo" => "bar"], &context),
    );
}

/// `[['value' => 'foo'], ['value' => 'bar']]`.
fn foo_and_bar() -> PhpArray {
    php_array![php_array!["value" => "foo"], php_array!["value" => "bar"]]
}

#[test]
fn testDenormalizeEntityWithACollectionProperty() {
    let owner = denormalize_owner("DummyOwner", php_array!["items" => foo_and_bar()]);

    let items = read(&owner, "items");
    assert_eq!(
        (
            ARRAY_COLLECTION.to_owned(),
            vec![Value::from("foo"), Value::from("bar")]
        ),
        (items.debug_type(), item_values(&items))
    );
}

/// `$owner->$method(...$arguments)`.
fn call(owner: &Object, method: &str, arguments: &[Value]) -> Value {
    php2rs_compatibility_tools::value::reflection::engine::call(owner, method, arguments).unwrap()
}

#[test]
fn testDeepPopulateReplacesTheElementsThroughTheAdderAndTheRemover() {
    declare();
    let owner = new(&class("DummyOwnerWithAdder"), &[]);
    let (foo, bar) = (item("foo"), item("bar"));
    call(&owner, "addItem", std::slice::from_ref(&foo));
    call(&owner, "addItem", std::slice::from_ref(&bar));
    php2rs_compatibility_tools::value::reflection::engine::write_property(
        &owner,
        "calls",
        Value::Array(PhpArray::new()),
    )
    .unwrap();
    let items = call(&owner, "getItems", &[]);

    let context = php_array![
        OBJECT_TO_POPULATE => Value::Object(Arc::clone(&owner)),
        DEEP_OBJECT_TO_POPULATE => true,
    ];
    create_serializer()
        .denormalize(
            Value::from(php_array!["items" => php_array![php_array!["value" => "baz"]]]),
            &class("DummyOwnerWithAdder"),
            None,
            &context,
        )
        .unwrap();

    let after = call(&owner, "getItems", &[]);
    assert!(items.identical(&after));
    assert_eq!(
        (
            Value::from("foo"),
            Value::from("bar"),
            Value::from(php_array!["remove foo", "remove bar", "add baz"]),
            vec![Value::from("baz")]
        ),
        (
            read(&foo, "value"),
            read(&bar, "value"),
            read(&Value::Object(owner), "calls"),
            item_values(&items)
        )
    );
}

#[test]
fn testDenormalizeCollectsInvalidScalarElements() {
    let error = create_serializer()
        .denormalize(
            Value::from(php_array!["numbers" => php_array![1, "x", 3]]),
            &class("DummyOwnerOfNumbers"),
            None,
            &php_array![COLLECT_DENORMALIZATION_ERRORS => true],
        )
        .unwrap_err();

    let partial = error.partial().expect("a PartialDenormalizationException");
    let paths: Vec<_> = partial
        .not_normalizable_errors
        .iter()
        .map(|error| error.not_normalizable_value().and_then(|e| e.path.clone()))
        .collect();
    assert_eq!(
        (
            vec![Some("numbers[1]".to_owned())],
            php_array![0 => 1, 2 => 3]
        ),
        (paths, to_array(&read(&partial.data, "numbers")))
    );
}

#[test]
fn testDenormalizeNestedCollections() {
    let owner = denormalize_owner(
        "DummyOwnerOfGroups",
        php_array!["groups" => php_array![
            php_array![php_array!["value" => "a"]],
            php_array![php_array!["value" => "b"], php_array!["value" => "c"]],
        ]],
    );

    let groups = read(&owner, "groups");
    let values: Vec<_> = to_array(&groups)
        .values()
        .map(|group| (group.debug_type(), item_values(group)))
        .collect();
    let array_collection = || ARRAY_COLLECTION.to_owned();
    assert_eq!(
        (
            array_collection(),
            vec![
                (array_collection(), vec![Value::from("a")]),
                (array_collection(), vec![Value::from("b"), Value::from("c")]),
            ]
        ),
        (groups.debug_type(), values)
    );
}

#[test]
fn testDenormalizeUnionElements() {
    let owner = denormalize_owner(
        "DummyOwnerOfShapes",
        php_array!["shapes" => php_array![php_array!["radius" => 1], php_array!["side" => 2]]],
    );

    let shapes = to_array(&read(&owner, "shapes"));
    let shapes: Vec<&Value> = shapes.values().collect();
    assert_eq!(
        (
            class("DummyCircle"),
            Value::Int(1),
            class("DummySquare"),
            Value::Int(2)
        ),
        (
            shapes[0].debug_type(),
            read(shapes[0], "radius"),
            shapes[1].debug_type(),
            read(shapes[1], "side")
        )
    );
}

#[rstest]
#[case::phpstan(true)]
#[case::phpdoc(false)]
fn testDenormalizeEntityWithALegacyCollectionUnionDocblock(#[case] phpstan: bool) {
    declare();
    let serializer = serializer(CollectionDenormalizer::new(), Some(type_extractor(phpstan)));

    let owner = serializer
        .denormalize(
            Value::from(php_array!["items" => foo_and_bar()]),
            &class("LegacyDummyOwner"),
            None,
            &PhpArray::new(),
        )
        .unwrap();

    let items = call(owner.as_object().expect("an owner"), "getItems", &[]);
    assert_eq!(
        vec![Value::from("foo"), Value::from("bar")],
        item_values(&items)
    );
}
