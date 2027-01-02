//! Port of StringTypeResolverTest.php.
//!
//! The anonymous classes of the tests are declared with their doc
//! comments ([`anonymous_class`]). `testClassNamesArePassedToAutoloadersAsWritten`
//! is n/a: classes are declared, there is no autoloader.
//!
//! Upstream: symfony/type-info Tests/TypeResolver/StringTypeResolverTest.php

#![expect(
    clippy::unwrap_used,
    reason = "test helpers and data providers; a failure fails the test"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::Key;
use php2rs_rustfony_type_info::reflection::{Function, Subject};
use php2rs_rustfony_type_info::ty::{ArrayShapeType, BuiltinType};
use php2rs_rustfony_type_info::type_context::TypeContext;
use php2rs_rustfony_type_info::type_context_factory::TypeContextFactory;
use php2rs_rustfony_type_info::type_resolver::{StringTypeResolver, TypeResolverInterface};
use php2rs_rustfony_type_info::{Exception, IsList, ShapeItem, Type, TypeIdentifier};
use rstest::rstest;

use crate::common::{
    ABSTRACT_DUMMY, DUMMY, DUMMY_BACKED_ENUM, DUMMY_BACKED_ENUM_INTERFACE, DUMMY_ENUM,
    anonymous_class, class, fixtures,
};

const FIXTURES: &str = "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\";
const UNSUPPORTED: &str = "Symfony\\Component\\TypeInfo\\Exception\\UnsupportedException";
const INVALID_ARGUMENT: &str = "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException";
const LOGIC: &str = "Symfony\\Component\\TypeInfo\\Exception\\LogicException";
const TYPE_CONTEXT: &str = "Symfony\\Component\\TypeInfo\\TypeContext\\TypeContext";

fn fixture(name: &str) -> String {
    fixtures();
    format!("{FIXTURES}{name}")
}

/// `setUp()`.
fn resolver() -> StringTypeResolver {
    StringTypeResolver::default()
}

fn resolver_with(aliases: &[(&str, &str)]) -> StringTypeResolver {
    StringTypeResolver::new(
        aliases
            .iter()
            .map(|(n, t)| ((*n).to_owned(), (*t).to_owned()))
            .collect(),
    )
}

fn array(value: Option<Type>, key: Option<Type>) -> Type {
    Type::array(value, key, IsList::No).unwrap()
}

fn list(value: Option<Type>) -> Type {
    Type::list(value).unwrap()
}

fn union(types: Vec<Type>) -> Type {
    Type::union(types).unwrap()
}

fn shape(entries: Vec<(Key, ShapeItem)>) -> Type {
    Type::array_shape(entries, true, None, None).unwrap()
}

fn entry(key: &str, ty: Type) -> (Key, ShapeItem) {
    (Key::from(key), ty.into())
}

fn optional(key: &str, ty: Type) -> (Key, ShapeItem) {
    (Key::from(key), ShapeItem::new(ty, true))
}

fn collection(ty: Type, value: Option<Type>, key: Option<Type>) -> Type {
    Type::collection(ty, value, key, IsList::No).unwrap()
}

fn generic(ty: Type, variables: Vec<Type>) -> Type {
    Type::generic(ty, variables).unwrap()
}

fn int_or_string() -> Type {
    union(vec![Type::int(), Type::string()])
}

/// The type aliases and templates of collection objects.
fn collection_object_rows(dummy_collection: &str) -> Vec<(Type, String, Option<TypeContext>)> {
    let collection = Type::collection(
        Type::object_of(dummy_collection),
        Some(Type::string()),
        Some(Type::int()),
        IsList::No,
    )
    .unwrap();
    let nullable = Type::nullable(collection.clone()).unwrap();
    let union = Type::union(vec![collection.clone(), Type::int()]).unwrap();
    let items = |ty: &Type| Some(context(&[], &[("Items", ty.clone())], &[]));
    vec![
        (collection.clone(), "Items".to_owned(), items(&collection)),
        (nullable.clone(), "Items".to_owned(), items(&nullable)),
        (union.clone(), "Items".to_owned(), items(&union)),
        (
            Type::list(Some(collection.clone())).unwrap(),
            "list<Items>".to_owned(),
            items(&collection),
        ),
        (
            Type::template("T", Some(collection.clone())),
            "T".to_owned(),
            Some(context(&[("T", collection)], &[], &[])),
        ),
    ]
}

fn context(
    templates: &[(&str, Type)],
    type_aliases: &[(&str, Type)],
    uses: &[(&str, &str)],
) -> TypeContext {
    TypeContext {
        uses: uses
            .iter()
            .map(|(a, c)| ((*a).to_owned(), (*c).to_owned()))
            .collect(),
        templates: templates
            .iter()
            .map(|(n, t)| ((*n).to_owned(), t.clone()))
            .collect(),
        type_aliases: type_aliases
            .iter()
            .map(|(n, t)| ((*n).to_owned(), t.clone()))
            .collect(),
        ..TypeContext::new(DUMMY, DUMMY)
    }
}

/// The rows of `resolveDataProvider()`.
#[expect(clippy::too_many_lines, reason = "upstream's data provider")]
fn resolve_data_provider() -> Vec<(Type, String, Option<TypeContext>)> {
    let type_context_factory = TypeContextFactory::with_string_type_resolver(
        Arc::new(StringTypeResolver::default()),
        Vec::new(),
    );
    let from_class = |name: &str| {
        Some(TypeContext::clone(
            &type_context_factory
                .create_from_class_name(name, None)
                .unwrap(),
        ))
    };
    let from_class_in = |called: &str, declaring: &str| {
        Some(TypeContext::clone(
            &type_context_factory
                .create_from_class_name(called, Some(declaring))
                .unwrap(),
        ))
    };

    // @template TFoo of int
    // @template TBar of string
    let dummy_template_key_union = anonymous_class(
        "class@anonymous\0StringTypeResolverTest.php:76$0",
        "/**\n         * @template TFoo of int\n         * @template TBar of string\n         */",
    );

    let dummy_collection = fixture("DummyCollection");
    let dummy_with_constants = fixture("DummyWithConstants");
    let dummy_with_constants_interface = fixture("DummyWithConstantsInterface");
    let dummy_with_templates = fixture("DummyWithTemplates");
    let get_price = class(&dummy_with_templates);
    let get_price = get_price.get_method("getPrice").unwrap();
    let get_price_context = type_context_factory
        .create_from_reflection(&Subject::Function(Function::Method(get_price)))
        .unwrap();

    let s = |text: &str| text.to_owned();
    let mut rows: Vec<(Type, String, Option<TypeContext>)> = vec![
        // callable
        (Type::callable(), s("callable(string, int): mixed"), None),
        // array
        (array(Some(Type::bool()), None), s("bool[]"), None),
        (array(Some(Type::bool()), None), s("array<bool>"), None),
        (
            array(Some(Type::bool()), Some(Type::int())),
            s("array<int, bool>"),
            None,
        ),
        (
            array(Some(Type::bool()), Some(Type::array_key())),
            s("array<array-key, bool>"),
            None,
        ),
        (
            array(Some(Type::bool()), Some(Type::array_key())),
            s("array<int|string, bool>"),
            None,
        ),
        (
            array(Some(Type::bool()), Some(Type::array_key())),
            s("non-empty-array<int|string, bool>"),
            None,
        ),
        (
            array(
                Some(Type::bool()),
                Some(Type::template("TKey", Some(int_or_string()))),
            ),
            s("array<TKey, bool>"),
            from_class(&dummy_collection),
        ),
        (
            array(
                Some(Type::template("TValue", Some(Type::mixed()))),
                Some(Type::template("TKey", Some(int_or_string()))),
            ),
            s("array<TKey, TValue>"),
            from_class(&dummy_collection),
        ),
        (
            array(
                Some(Type::template("TValue", Some(Type::mixed()))),
                Some(Type::array_key()),
            ),
            s("array<array-key, TValue>"),
            from_class(&dummy_collection),
        ),
        (
            array(
                Some(Type::bool()),
                Some(union(vec![
                    Type::template("TFoo", Some(Type::int())),
                    Type::template("TBar", Some(Type::string())),
                ])),
            ),
            s("array<TFoo|TBar, bool>"),
            from_class(&dummy_template_key_union),
        ),
        // explicitly test both with fully qualified class name and with imported short class name
        (
            array(Some(Type::bool()), Some(Type::array_key())),
            format!(
                "array<\\{dummy_with_constants}::DUMMY_STRING_A|DummyWithConstants::DUMMY_INT_A, bool>"
            ),
            from_class(&dummy_with_constants),
        ),
        // list
        (list(Some(Type::bool())), s("list<bool>"), None),
        (list(Some(Type::bool())), s("non-empty-list<bool>"), None),
        (
            list(Some(Type::template("TValue", Some(Type::mixed())))),
            s("list<TValue>"),
            from_class(&dummy_collection),
        ),
        // array shape
        (
            shape(vec![
                entry("foo", Type::true_type()),
                (Key::Int(1), Type::false_type().into()),
            ]),
            s("array{foo: true, 1: false}"),
            None,
        ),
        (
            shape(vec![optional("foo", Type::bool())]),
            s("array{foo?: bool}"),
            None,
        ),
        (
            Type::array_shape(vec![entry("foo", Type::bool())], false, None, None).unwrap(),
            s("array{foo: bool, ...}"),
            None,
        ),
        (
            Type::array_shape(
                vec![entry("foo", Type::bool())],
                true,
                Some(Type::int()),
                Some(Type::string()),
            )
            .unwrap(),
            s("array{foo: bool, ...<int, string>}"),
            None,
        ),
        (
            Type::array_shape(
                vec![entry("foo", Type::bool())],
                true,
                None,
                Some(Type::int()),
            )
            .unwrap(),
            s("array{foo: bool, ...<int>}"),
            None,
        ),
        (
            shape(vec![
                entry(
                    "foo",
                    union(vec![
                        Type::bool(),
                        Type::float(),
                        Type::int(),
                        Type::null(),
                        Type::string(),
                    ]),
                ),
                entry("bar", Type::string()),
            ]),
            s("array{foo: scalar|null, bar: string}"),
            None,
        ),
        (
            shape(vec![
                entry("foo", Type::int()),
                entry("bar baz", Type::string()),
            ]),
            s("array{'foo': int, \"bar baz\": string}"),
            None,
        ),
        (
            shape(vec![(Key::Int(0), Type::int().into())]),
            s("array{'0': int}"),
            None,
        ),
        (
            shape(vec![
                (Key::Int(0), Type::int().into()),
                (Key::Int(1), Type::string().into()),
            ]),
            s("array{int, string}"),
            None,
        ),
        (
            shape(vec![entry("it's", Type::int())]),
            s("array{'it\\'s': int}"),
            None,
        ),
        // object
        (Type::object(), s("object"), None),
        // object shape
        (
            Type::object_shape(vec![
                entry("foo", Type::true_type()),
                entry("bar", Type::false_type()),
            ]),
            s("object{foo: true, bar: false}"),
            None,
        ),
        (
            Type::object_shape(vec![optional("foo", Type::bool())]),
            s("object{foo?: bool}"),
            None,
        ),
        (
            Type::object_shape(vec![entry("foo bar", Type::int())]),
            s("object{'foo bar': int}"),
            None,
        ),
        // this
        (
            Type::object_of(DUMMY),
            s("$this"),
            from_class_in(DUMMY, ABSTRACT_DUMMY),
        ),
        // const
        (array(None, None), s("array[1, 2, 3]"), None),
        (Type::false_type(), s("false"), None),
        (Type::float(), s("1.23"), None),
        (Type::int(), s("1"), None),
        (Type::null(), s("null"), None),
        (Type::string(), s("\"string\""), None),
        (Type::true_type(), s("true"), None),
        // const fetch
        (
            Type::string(),
            format!("{dummy_with_constants}::DUMMY_STRING_*"),
            None,
        ),
        (
            Type::string(),
            format!("{dummy_with_constants}::DUMMY_STRING_A"),
            None,
        ),
        (
            Type::string(),
            s("DummyWithConstants::DUMMY_STRING_A"),
            from_class(&dummy_with_constants),
        ),
        (
            Type::string(),
            s("self::DUMMY_STRING_A"),
            from_class(&dummy_with_constants),
        ),
        (
            Type::int(),
            s("static::DUMMY_INT_*"),
            from_class(&dummy_with_constants),
        ),
        (
            Type::int(),
            format!("{dummy_with_constants}::DUMMY_INT_*"),
            None,
        ),
        (
            Type::int(),
            format!("{dummy_with_constants}::DUMMY_INT_A"),
            None,
        ),
        (
            Type::float(),
            format!("{dummy_with_constants}::DUMMY_FLOAT_*"),
            None,
        ),
        (
            Type::true_type(),
            format!("{dummy_with_constants}::DUMMY_TRUE_*"),
            None,
        ),
        (
            Type::false_type(),
            format!("{dummy_with_constants}::DUMMY_FALSE_*"),
            None,
        ),
        (
            Type::null(),
            format!("{dummy_with_constants}::DUMMY_NULL_*"),
            None,
        ),
        (
            array(None, Some(int_or_string())),
            format!("{dummy_with_constants}::DUMMY_ARRAY_*"),
            None,
        ),
        (
            Type::enum_of(DUMMY_ENUM, Some(BuiltinType::new(TypeIdentifier::String))).unwrap(),
            format!("{dummy_with_constants}::DUMMY_ENUM_*"),
            None,
        ),
        (
            union(vec![
                Type::enum_of(DUMMY_ENUM, Some(BuiltinType::new(TypeIdentifier::String))).unwrap(),
                array(Some(Type::mixed()), Some(int_or_string())),
                Type::string(),
                Type::int(),
                Type::float(),
                Type::bool(),
                Type::null(),
            ]),
            format!("{dummy_with_constants}::DUMMY_MIX_*"),
            None,
        ),
        // const fetch on interface
        (
            Type::string(),
            format!("{dummy_with_constants_interface}::DUMMY_STRING_*"),
            None,
        ),
        (
            Type::int(),
            format!("{dummy_with_constants_interface}::DUMMY_INT_*"),
            None,
        ),
        (
            array(Some(Type::string()), Some(Type::string())),
            format!(
                "array<{dummy_with_constants_interface}::DUMMY_STRING_*, {dummy_with_constants_interface}::DUMMY_STRING_*>"
            ),
            None,
        ),
    ];

    // identifiers
    for (ty, string) in [
        (Type::bool(), "bool"),
        (Type::bool(), "boolean"),
        (Type::true_type(), "true"),
        (Type::false_type(), "false"),
        (Type::int(), "int"),
        (Type::int(), "integer"),
        (Type::int(), "positive-int"),
        (Type::int(), "negative-int"),
        (Type::int(), "non-positive-int"),
        (Type::int(), "non-negative-int"),
        (Type::int(), "non-zero-int"),
        (Type::float(), "float"),
        (Type::float(), "double"),
        (Type::string(), "string"),
        (Type::string(), "class-string"),
        (Type::string(), "trait-string"),
        (Type::string(), "interface-string"),
        (Type::string(), "callable-string"),
        (Type::string(), "numeric-string"),
        (Type::string(), "lowercase-string"),
        (Type::string(), "non-empty-lowercase-string"),
        (Type::string(), "non-empty-string"),
        (Type::string(), "non-falsy-string"),
        (Type::string(), "truthy-string"),
        (Type::string(), "literal-string"),
        (Type::string(), "html-escaped-string"),
        (Type::resource(), "resource"),
        (Type::object(), "object"),
        (Type::callable(), "callable"),
        (array(None, None), "array"),
        (array(None, None), "non-empty-array"),
        (list(None), "list"),
        (list(None), "non-empty-list"),
        (Type::iterable(None, None).unwrap(), "iterable"),
        (Type::mixed(), "mixed"),
        (Type::null(), "null"),
        (Type::void(), "void"),
        (Type::never(), "never"),
        (Type::never(), "never-return"),
        (Type::never(), "never-returns"),
        (Type::never(), "no-return"),
        (Type::array_key(), "array-key"),
        (
            union(vec![
                Type::int(),
                Type::float(),
                Type::string(),
                Type::bool(),
            ]),
            "scalar",
        ),
        (union(vec![Type::int(), Type::float()]), "number"),
        (
            union(vec![Type::int(), Type::float(), Type::string()]),
            "numeric",
        ),
    ] {
        rows.push((ty, s(string), None));
    }
    rows.extend([
        (
            Type::object_of(ABSTRACT_DUMMY),
            s("self"),
            from_class_in(DUMMY, ABSTRACT_DUMMY),
        ),
        (
            Type::object_of(DUMMY),
            s("static"),
            from_class_in(DUMMY, ABSTRACT_DUMMY),
        ),
        (
            Type::object_of(ABSTRACT_DUMMY),
            s("parent"),
            from_class(DUMMY),
        ),
        (Type::object_of(DUMMY), s("Dummy"), from_class(DUMMY)),
        (
            Type::enum_of(DUMMY_ENUM, None).unwrap(),
            s("DummyEnum"),
            from_class(DUMMY_ENUM),
        ),
        (
            Type::enum_of(DUMMY_BACKED_ENUM, None).unwrap(),
            s("DummyBackedEnum"),
            from_class(DUMMY_BACKED_ENUM),
        ),
        (
            Type::object_of(DUMMY_BACKED_ENUM_INTERFACE),
            s("DummyBackedEnumInterface"),
            from_class(DUMMY_BACKED_ENUM_INTERFACE),
        ),
        (
            Type::template("T", Some(union(vec![Type::int(), Type::string()]))),
            s("T"),
            from_class(&dummy_with_templates),
        ),
        (Type::template("V", None), s("V"), get_price_context),
        // nullable
        (Type::nullable(Type::int()).unwrap(), s("?int"), None),
        // generic
        (
            generic(
                Type::object_of("DateTime"),
                vec![Type::string(), Type::bool()],
            ),
            s("DateTime<string, bool>"),
            None,
        ),
        (
            generic(
                Type::object_of("DateTime"),
                vec![generic(Type::object_of("Stringable"), vec![Type::bool()])],
            ),
            s("DateTime<Stringable<bool>>"),
            None,
        ),
        (Type::int(), s("int<0, 100>"), None),
        (
            Type::string(),
            format!("value-of<{DUMMY_BACKED_ENUM}>"),
            None,
        ),
        (Type::int(), s("key-of<list<bool>>"), None),
        (Type::bool(), s("value-of<list<bool>>"), None),
        // union
        (int_or_string(), s("int|string"), None),
        (Type::mixed(), s("int|mixed"), None),
        (Type::mixed(), s("mixed|int"), None),
        // intersection
        (
            Type::intersection(vec![
                Type::object_of("DateTime"),
                Type::object_of("Stringable"),
            ])
            .unwrap(),
            s("DateTime&Stringable"),
            None,
        ),
        // DNF
        (
            union(vec![
                Type::int(),
                Type::intersection(vec![
                    Type::object_of("DateTime"),
                    Type::object_of("Stringable"),
                ])
                .unwrap(),
            ]),
            s("int|(DateTime&Stringable)"),
            None,
        ),
    ]);

    // collection objects
    for name in ["Traversable", "Iterator", "IteratorAggregate"] {
        let object = || Type::object_of(name);
        rows.push((collection(object(), None, None), s(name), None));
        rows.push((
            collection(object(), Some(Type::string()), None),
            format!("{name}<string>"),
            None,
        ));
        rows.push((
            collection(object(), Some(Type::bool()), Some(Type::string())),
            format!("{name}<string, bool>"),
            None,
        ));
    }
    rows.push((
        collection(
            Type::object_of(&dummy_collection),
            Some(Type::bool()),
            Some(Type::string()),
        ),
        format!("{dummy_collection}<string, bool>"),
        None,
    ));
    rows.push((
        collection(
            Type::object_of("Generator"),
            Some(Type::bool()),
            Some(Type::string()),
        ),
        s("Generator<string, bool, mixed, void>"),
        None,
    ));
    rows.extend(collection_object_rows(&dummy_collection));

    rows.extend([
        (Type::string(), s("String"), None),
        (Type::int(), s("Int"), None),
        (Type::int(), s("Integer"), None),
        (Type::bool(), s("Bool"), None),
        (Type::bool(), s("Boolean"), None),
        (Type::float(), s("Double"), None),
        (Type::mixed(), s("MIXED"), None),
        (Type::null(), s("NULL"), None),
        (Type::string(), s("Non-Empty-String"), None),
        (array(None, None), s("Array"), None),
        (list(Some(Type::string())), s("List<String>"), None),
        // mixed-case value-of enum
        (
            Type::string(),
            format!("Value-Of<{DUMMY_BACKED_ENUM}>"),
            None,
        ),
        // mixed-case value-of list
        (Type::bool(), s("Value-Of<list<Bool>>"), None),
        // mixed-case key-of array
        (Type::string(), s("Key-Of<array<String, Bool>>"), None),
        // uppercase key-of list
        (Type::int(), s("KEY-OF<LIST<Bool>>"), None),
        // nested mixed-case generic keywords
        (
            array(Some(Type::bool()), Some(Type::string())),
            s("array<Key-Of<array<string, bool>>, VALUE-OF<list<Bool>>>"),
            None,
        ),
        (
            array(Some(list(Some(Type::int()))), Some(Type::string())),
            s("Array<String, List<Integer>>"),
            None,
        ),
        (
            shape(vec![
                entry("Array", Type::string()),
                optional("List", Type::int()),
                entry("NON-EMPTY-ARRAY", Type::bool()),
            ]),
            s("array{Array: String, List?: Integer, NON-EMPTY-ARRAY: Bool}"),
            None,
        ),
        (
            shape(vec![entry("Array{", Type::string())]),
            s("array{'Array{': String}"),
            None,
        ),
        (
            shape(vec![entry(
                "KEY",
                shape(vec![entry("NESTED", Type::string())]),
            )]),
            s("array{KEY: array{NESTED: String}}"),
            None,
        ),
        (Type::nullable(Type::int()).unwrap(), s("?Int"), None),
        (Type::object_of(DUMMY), s("Self"), from_class(DUMMY)),
        (
            Type::object_of(DUMMY),
            s("Number"),
            Some(context(&[], &[], &[("Number", DUMMY)])),
        ),
        (
            Type::template("Number", Some(Type::bool())),
            s("Number"),
            Some(context(&[("Number", Type::bool())], &[], &[])),
        ),
        (
            Type::string(),
            s("Number"),
            Some(context(&[], &[("Number", Type::string())], &[])),
        ),
        (
            Type::list(Some(Type::int())).unwrap(),
            s("list<Number>"),
            Some(TypeContext {
                inherited_template_types: vec![("Number".to_owned(), Type::int())],
                ..context(&[("Number", Type::bool())], &[], &[])
            }),
        ),
        // type aliases
        (
            Type::int(),
            s("CustomInt"),
            from_class(&fixture("DummyWithTypeAliases")),
        ),
        (
            Type::string(),
            s("CustomString"),
            from_class(&fixture("DummyWithTypeAliases")),
        ),
        (
            Type::template("T", None),
            s("AliasWithTemplate"),
            from_class(&fixture("DummyWithTemplateTypeAlias")),
        ),
    ]);
    rows.extend(resolve_data_provider_8_1_14(&dummy_template_key_union));
    rows
}

/// The rows `resolveDataProvider()` got with 8.1.11 to 8.1.14.
#[expect(
    clippy::too_many_lines,
    reason = "upstream's data provider, case by case"
)]
fn resolve_data_provider_8_1_14(
    dummy_template_key_union: &str,
) -> Vec<(Type, String, Option<TypeContext>)> {
    let from_class = |name: &str| {
        let factory = TypeContextFactory::with_string_type_resolver(
            Arc::new(StringTypeResolver::default()),
            Vec::new(),
        );
        let type_context = factory.create_from_class_name(name, None).unwrap();
        Some(TypeContext::clone(&type_context))
    };
    let s = str::to_owned;
    let nullable = |ty: Type| Type::nullable(ty).unwrap();
    let list_shape = |items: &[(i64, Type)], extra: Option<Type>| {
        let shape = items
            .iter()
            .map(|(key, ty)| (Key::Int(*key), ShapeItem::new(ty.clone(), false)))
            .collect();
        let key = extra.is_some().then(Type::int);
        Type::ArrayShape(ArrayShapeType::with_list(shape, key, extra, IsList::Yes).unwrap())
    };
    vec![
        (
            list_shape(&[(0, Type::int()), (1, Type::string())], None),
            s("list{int, string}"),
            None,
        ),
        (
            list_shape(&[(0, Type::int())], Some(Type::string())),
            s("list{int, ...<string>}"),
            None,
        ),
        (list_shape(&[], Some(Type::mixed())), s("list{...}"), None),
        (
            list_shape(&[(0, Type::int())], None),
            s("non-empty-list{int}"),
            None,
        ),
        (Type::float(), s("positive-float"), None),
        (Type::float(), s("negative-float"), None),
        (Type::float(), s("non-positive-float"), None),
        (Type::float(), s("non-negative-float"), None),
        (Type::float(), s("finite-float"), None),
        (Type::float(), s("float<0.0, 100.0>"), None),
        (Type::float(), s("float<0.0, max>"), None),
        (Type::float(), s("float<min, -1.5>"), None),
        (Type::string(), s("enum-string"), None),
        (Type::string(), s("decimal-int-string"), None),
        (Type::string(), s("non-decimal-int-string"), None),
        (Type::string(), s("uppercase-string"), None),
        (Type::string(), s("non-empty-uppercase-string"), None),
        (Type::string(), s("non-empty-literal-string"), None),
        (Type::string(), s("'asc'|'desc'"), None),
        (Type::object_of(DUMMY), format!("\\{DUMMY}"), None),
        (
            Type::enum_of(DUMMY_BACKED_ENUM, None).unwrap(),
            format!("\\{DUMMY_BACKED_ENUM}"),
            None,
        ),
        (nullable(Type::float()), s("float<0.0, max>|null"), None),
        (Type::string(), format!("enum-string<{DUMMY_ENUM}>"), None),
        (Type::bool(), s("true|false"), None),
        (Type::bool(), s("bool|true"), None),
        (nullable(Type::bool()), s("true|false|null"), None),
        (
            union(vec![
                Type::bool(),
                Type::float(),
                Type::int(),
                Type::string(),
            ]),
            s("scalar|false"),
            None,
        ),
        (Type::object(), s("object|DateTime"), None),
        (nullable(Type::object()), s("DateTime|object|null"), None),
        (Type::int(), s("int|int"), None),
        (nullable(Type::int()), s("positive-int|0|null"), None),
        // conditional types
        (
            union(vec![
                array(Some(Type::string()), None),
                list(Some(Type::int())),
            ]),
            s("($flag is null ? array<string> : list<int>)"),
            None,
        ),
        (
            union(vec![
                list(Some(Type::template("TFoo", Some(Type::int())))),
                Type::string(),
                Type::null(),
            ]),
            s("(TFoo is int ? list<TFoo> : string|null)"),
            from_class(dummy_template_key_union),
        ),
        (Type::bool(), s("($flag is true ? true : false)"), None),
        (
            union(vec![Type::int(), Type::float(), Type::string()]),
            s("($flag is true ? (TFoo is int ? int : float) : string)"),
            None,
        ),
        // intersections
        (Type::object_of("DateTime"), s("DateTime&DateTime"), None),
        (
            shape(vec![
                optional("limit", Type::int()),
                optional("offset", Type::int()),
                optional("name", Type::string()),
            ]),
            s("array{limit?: int, offset?: int}&array{name?: string}"),
            None,
        ),
        (
            shape(vec![
                entry("foo", Type::int()),
                entry("bar", Type::string()),
            ]),
            s("array{foo?: int}&array{foo: int, bar: string}"),
            None,
        ),
        (
            Type::array_shape(
                vec![entry("foo", Type::int()), entry("bar", Type::string())],
                false,
                None,
                None,
            )
            .unwrap(),
            s("array{foo: int, ...}&array{bar: string, ...}"),
            None,
        ),
        (
            list_shape(&[(0, Type::int())], None),
            s("list{0?: int}&array{0: int}"),
            None,
        ),
    ]
}

#[test]
fn testResolve() {
    let resolver = resolver();
    let mut failures = Vec::new();
    for (expected_type, string, type_context) in resolve_data_provider() {
        match resolver.resolve(&Subject::String(&string), type_context.as_ref()) {
            Ok(actual) if actual == expected_type => {}
            other => failures.push(format!("{string}: expected {expected_type}, got {other:?}")),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn testResolveStringable() {
    let resolver = resolver();
    let mut failures = Vec::new();
    for (expected_type, string, type_context) in resolve_data_provider() {
        let stringable = php2rs_compatibility_tools::value::object::StringableObject::object(
            "class@anonymous",
            string.as_str(),
        );
        match resolver.resolve(&Subject::Value(&stringable), type_context.as_ref()) {
            Ok(actual) if actual == expected_type => {}
            other => failures.push(format!("{string}: expected {expected_type}, got {other:?}")),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn testResolveWithExtraTypeAlias() -> Result<(), Exception> {
    let resolver = resolver_with(&[
        ("CustomAlias", "int"),
        ("CustomPair", "array{0: CustomAlias, 1: CustomAlias}"),
    ]);

    assert_eq!(Type::int(), resolver.resolve_string("CustomAlias", None)?);
    assert_eq!(
        shape(vec![
            (Key::Int(0), Type::int().into()),
            (Key::Int(1), Type::int().into())
        ]),
        resolver.resolve_string("CustomPair", None)?
    );
    Ok(())
}

#[test]
fn testDeclaredIdentifierTakesPrecedenceOverKeywordCase() -> Result<(), Exception> {
    let resolver = resolver_with(&[("Number", "string")]);

    assert_eq!(Type::string(), resolver.resolve_string("Number", None)?);
    assert_eq!(
        union(vec![Type::int(), Type::float()]),
        resolver.resolve_string("number", None)?
    );
    Ok(())
}

#[test]
fn testDeclaredGenericAliasesTakePrecedenceOverKeywordCase() -> Result<(), Exception> {
    let resolver = resolver_with(&[("Value-Of", "DateTime"), ("Key-Of", "DateTime")]);

    for name in ["Value-Of", "Key-Of"] {
        assert_eq!(
            generic(Type::object_of("DateTime"), vec![Type::string()]),
            resolver.resolve_string(&format!("{name}<string>"), None)?
        );
    }
    Ok(())
}

#[test]
fn testContextGenericAliasesTakePrecedenceOverKeywordCase() -> Result<(), Exception> {
    let context = context(
        &[],
        &[
            ("Value-Of", Type::object_of("DateTime")),
            ("Key-Of", Type::object_of("DateTime")),
        ],
        &[],
    );

    for name in ["Value-Of", "Key-Of"] {
        assert_eq!(
            generic(Type::object_of("DateTime"), vec![Type::string()]),
            resolver().resolve_string(&format!("{name}<string>"), Some(&context))?
        );
    }
    Ok(())
}

#[test]
fn testCannotResolveUppercaseShape() {
    for (subject, keyword) in [
        ("Array{KEY: String}", "Array"),
        ("Array {KEY: String}", "Array"),
        ("Array\n{KEY: String}", "Array"),
        ("Array\n *  {KEY: String}", "Array"),
        ("List\t{String}", "List"),
        ("ARRAY{KEY?: String, ...<String, Integer>}", "ARRAY"),
        ("List{String, Integer}", "List"),
        ("Non-Empty-Array{KEY: String}", "Non-Empty-Array"),
        ("Non-Empty-List{String}", "Non-Empty-List"),
        ("?Array{KEY: String}", "Array"),
        ("String|Array{KEY: String}", "Array"),
    ] {
        let e = resolver().resolve_string(subject, None).unwrap_err();
        assert_eq!(e.class(), UNSUPPORTED, "{subject}");
        assert_eq!(
            format!(
                "Use \"{}{{...}}\" instead of \"{keyword}{{...}}\" for shape types.",
                keyword.to_lowercase()
            ),
            e.previous().unwrap().message(),
            "{subject}"
        );
    }
}

#[test]
fn testUnknownIdentifierIsReportedAsWritten() {
    let e = resolver().resolve_string("UnknownClass", None).unwrap_err();
    assert_eq!(e.class(), UNSUPPORTED);
    assert_eq!(
        "Unhandled \"UnknownClass\" identifier.",
        e.previous().unwrap().message()
    );
}

#[track_caller]
fn assert_throws(class: &str, result: Result<Type, Exception>) {
    match result {
        Err(e) => assert_eq!(e.class(), class, "{e:?}"),
        Ok(ty) => panic!("expected {class}, got {ty}"),
    }
}

#[test]
fn testExtraTypeAliasNamesAreCaseSensitive() {
    let resolver = resolver_with(&[("custom", "string")]);
    assert_throws(UNSUPPORTED, resolver.resolve_string("Custom", None));
}

#[test]
fn testTypeAliasNamesAreCaseSensitive() {
    let context = context(&[], &[("custom", Type::string())], &[]);
    assert_throws(
        UNSUPPORTED,
        resolver().resolve_string("Custom", Some(&context)),
    );
}

#[test]
fn testTemplateNamesAreCaseSensitive() {
    let context = context(&[("t", Type::string())], &[], &[]);
    assert_throws(UNSUPPORTED, resolver().resolve_string("T", Some(&context)));
}

#[test]
fn testThrowWhenResolvingRecursiveExtraTypeAlias() {
    let resolver = resolver_with(&[("Foo", "list<Foo>")]);
    let e = resolver.resolve_string("Foo", None).unwrap_err();
    assert_eq!(e.class(), LOGIC);
    assert_eq!(
        e.message(),
        "Cannot resolve \"Foo\" type alias as it is recursive."
    );
}

#[test]
fn testCannotResolveNonStringType() {
    assert_throws(
        UNSUPPORTED,
        resolver().resolve(
            &Subject::Value(&php2rs_compatibility_tools::value::Value::Int(123)),
            None,
        ),
    );
}

#[test]
fn testCannotResolveThisWithoutTypeContext() {
    assert_throws(INVALID_ARGUMENT, resolver().resolve_string("$this", None));
}

#[test]
fn testCannotResolveSelfWithoutTypeContext() {
    assert_throws(INVALID_ARGUMENT, resolver().resolve_string("self", None));
}

#[test]
fn testCannotResolveStaticWithoutTypeContext() {
    assert_throws(INVALID_ARGUMENT, resolver().resolve_string("static", None));
}

#[test]
fn testCannotResolveParentWithoutTypeContext() {
    assert_throws(INVALID_ARGUMENT, resolver().resolve_string("parent", None));
}

#[test]
fn testCannotResolveClassKeywordConstantWithoutTypeContext() {
    for (ty, keyword) in [
        ("self::FOO", "self"),
        ("static::FOO_*", "static"),
        ("parent::FOO", "parent"),
    ] {
        let e = resolver().resolve_string(ty, None).unwrap_err();
        assert_eq!(e.class(), INVALID_ARGUMENT);
        assert_eq!(
            e.message(),
            format!("A \"{TYPE_CONTEXT}\" must be provided to resolve \"{keyword}\".")
        );
    }
}

#[test]
fn testCannotResolveUnknownIdentifier() {
    assert_throws(UNSUPPORTED, resolver().resolve_string("unknown", None));
}

#[test]
fn testCannotResolveUnknownConstant() {
    assert_throws(
        UNSUPPORTED,
        resolver().resolve_string(&format!("{}::UNKNOWN", fixture("DummyWithConstants")), None),
    );
}

#[test]
fn testCannotResolveKeyOfInvalidType() {
    assert_throws(UNSUPPORTED, resolver().resolve_string("key-of<int>", None));
}

#[test]
fn testCannotResolveValueOfInvalidType() {
    assert_throws(
        UNSUPPORTED,
        resolver().resolve_string("value-of<int>", None),
    );
}

#[test]
fn testCannotResolveListWithKeyType() {
    assert_throws(
        UNSUPPORTED,
        resolver().resolve_string("list<int, string>", None),
    );
}

#[test]
fn testCannotResolveInvalidNonEmptyListWithKeyType() {
    assert_throws(
        UNSUPPORTED,
        resolver().resolve_string("non-empty-list<int, string>", None),
    );
}

#[test]
fn testCannotResolveInvalidArrayKeyType() {
    assert_throws(
        INVALID_ARGUMENT,
        resolver().resolve_string("array<mixed, string>", None),
    );
}

#[test]
fn testCannotResolveInvalidUnionArrayKeyType() {
    assert_throws(
        INVALID_ARGUMENT,
        resolver().resolve_string("array<int|mixed, string>", None),
    );
}

fn anonymous_context(name: &str, doc_comment: &str) -> TypeContext {
    let dummy_class = anonymous_class(name, doc_comment);
    let type_context_factory = TypeContextFactory::with_string_type_resolver(
        Arc::new(StringTypeResolver::default()),
        Vec::new(),
    );
    TypeContext::clone(
        &type_context_factory
            .create_from_class_name(&dummy_class, None)
            .unwrap(),
    )
}

#[test]
fn testCannotResolveInvalidTemplateKeyType() {
    let context = anonymous_context(
        "class@anonymous\0StringTypeResolverTest.php:497$0",
        "/**\n         * @template TKey of mixed\n         */",
    );
    assert_throws(
        INVALID_ARGUMENT,
        resolver().resolve_string("array<TKey, string>", Some(&context)),
    );
}

#[test]
fn testCannotResolveUnionTemplateKeyTypeWithInvalidBound() {
    let context = anonymous_context(
        "class@anonymous\0StringTypeResolverTest.php:511$0",
        "/**\n         * @template TFoo of int\n         * @template TBar of float\n         */",
    );
    assert_throws(
        INVALID_ARGUMENT,
        resolver().resolve_string("array<TFoo|TBar, string>", Some(&context)),
    );
}

#[test]
fn testCannotResolveInvalidScalarArrayKeyType() {
    assert_throws(
        INVALID_ARGUMENT,
        resolver().resolve_string("array<scalar, string>", None),
    );
}

#[rstest]
#[case("array<int,")]
#[case("array{a: int")]
#[case("int|")]
fn testCannotResolveMalformedType(#[case] subject: &str) {
    let e = resolver().resolve_string(subject, None).unwrap_err();
    assert_eq!(e.class(), UNSUPPORTED);
    assert_eq!(e.message(), format!("Cannot resolve \"{subject}\"."));
}

#[rstest]
#[case("array{foo: int}&array{foo: string}")]
#[case("array{foo: int}&array{bar: string, ...}")]
#[case("array{foo: int, ...<string, int>}&array{bar: int, ...}")]
#[case("array{foo: int}&array<string, int>")]
#[case("int&string")]
#[case("DateTime&array{foo: int}")]
#[case("int|(DateTime&array{foo: int})")]
fn testCannotResolveIntersectionOfNonObjectTypes(#[case] ty: &str) {
    assert_throws(UNSUPPORTED, resolver().resolve_string(ty, None));
}

#[rstest]
#[case("void|int")]
#[case("never|int")]
#[case("?void")]
#[case("?never")]
fn testCannotResolveUnionWithStandaloneType(#[case] ty: &str) {
    assert_throws(UNSUPPORTED, resolver().resolve_string(ty, None));
}

#[test]
fn testCannotResolveListShapeWithStringKey() {
    assert_throws(
        UNSUPPORTED,
        resolver().resolve_string("list{foo: int}", None),
    );
}
