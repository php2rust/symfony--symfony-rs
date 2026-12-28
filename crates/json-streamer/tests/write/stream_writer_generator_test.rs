//! Port of symfony/json-streamer Tests/Write/StreamWriterGeneratorTest.php.
//!
//! Each case writes to a directory of its own (upstream's tests share one
//! and run one at a time).
//!
//! Upstream: symfony/json-streamer Tests/Write/StreamWriterGeneratorTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_json_streamer::mapping::write::AttributePropertyMetadataLoader;
use php2rs_rustfony_json_streamer::mapping::{
    Context, GenericTypePropertyMetadataLoader, Metadata, PropertyMetadata, PropertyMetadataLoader,
    PropertyMetadataLoaderInterface, ValueTransformerRef,
};
use php2rs_rustfony_json_streamer::php::Closure;
use php2rs_rustfony_json_streamer::transformer::DateTimeValueObjectTransformer;
use php2rs_rustfony_json_streamer::write::StreamWriterGenerator;
use php2rs_rustfony_json_streamer::{Error, Result};
use rstest::rstest;
use symfony_type_info::type_context_factory::TypeContextFactory;
use symfony_type_info::type_resolver::StringTypeResolver;
use symfony_type_info::{IsList, Type};

use crate::declared::{declare, model, upstream_tests};
use crate::fixtures::{
    BooleanToStringValueTransformer, DoubleIntAndCastToStringValueTransformer,
    SyntheticPropertyMetadataLoader, property, service_container, transformer_class, value_object,
};
use crate::mapping::type_resolver;
use crate::support::{assert_invalid_argument, options};

const UNSUPPORTED: &str = "Symfony\\Component\\JsonStreamer\\Exception\\UnsupportedException";
const RUNTIME: &str = "Symfony\\Component\\JsonStreamer\\Exception\\RuntimeException";

/// `sys_get_temp_dir().'/symfony_json_streamer_test/stream_writer'`, one
/// per case, emptied.
fn stream_writers_dir(case: &str) -> String {
    let dir = std::env::temp_dir()
        .join("symfony_json_streamer_test")
        .join("stream_writer")
        .join(case);
    let _ = std::fs::remove_dir_all(&dir);
    dir.to_string_lossy().into_owned()
}

pub(crate) fn type_context_factory() -> Arc<TypeContextFactory> {
    Arc::new(TypeContextFactory::with_string_type_resolver(
        Arc::new(StringTypeResolver::default()),
        Vec::new(),
    ))
}

fn default_loader() -> Arc<dyn PropertyMetadataLoaderInterface> {
    Arc::new(GenericTypePropertyMetadataLoader::new(
        Arc::new(AttributePropertyMetadataLoader::new(
            Arc::new(PropertyMetadataLoader::new(type_resolver())),
            service_container(vec![
                (
                    transformer_class("DoubleIntAndCastToStringValueTransformer"),
                    property(DoubleIntAndCastToStringValueTransformer),
                ),
                (
                    transformer_class("BooleanToStringValueTransformer"),
                    property(BooleanToStringValueTransformer),
                ),
            ]),
            type_resolver(),
        )),
        type_context_factory(),
    ))
}

pub(crate) fn object(name: &str) -> Type {
    Type::object_of(&model(name))
}

pub(crate) fn backed_enum(backing: Option<Type>) -> Type {
    let backing = backing.map(|b| match b {
        Type::Builtin(b) => b,
        _ => unreachable!("a builtin type"),
    });
    Type::enum_of(&crate::declared::fixture("Enum\\DummyBackedEnum"), backing).unwrap()
}

pub(crate) fn list(value: Type) -> Type {
    Type::list(Some(value)).unwrap()
}

pub(crate) fn dict(value: Type) -> Type {
    Type::dict(Some(value)).unwrap()
}

pub(crate) fn nullable(ty: Type) -> Type {
    Type::nullable(ty).unwrap()
}

#[rstest]
#[case::scalar("scalar", Type::int(), None)]
#[case::null("null", Type::null(), None)]
#[case::bool("bool", Type::bool(), None)]
#[case::mixed("mixed", Type::mixed(), None)]
#[case::backed_enum("backed_enum", backed_enum(Some(Type::string())), None)]
#[case::nullable_backed_enum(
    "nullable_backed_enum",
    nullable(backed_enum(Some(Type::string()))),
    None
)]
#[case::list("list", Type::list(None).unwrap(), None)]
#[case::bool_list("bool_list", list(Type::bool()), None)]
#[case::null_list("null_list", list(Type::null()), None)]
#[case::object_list("object_list", list(object("DummyWithNameAttributes")), None)]
#[case::nullable_object_list(
    "nullable_object_list",
    nullable(list(object("DummyWithNameAttributes"))),
    None
)]
#[case::nested_list("nested_list", list(object("DummyWithList")), None)]
#[case::double_nested_list("double_nested_list", list(object("DummyWithNestedList")), None)]
#[case::object_with_nested_list_self(
    "object_with_nested_list_self",
    object("DummyWithNestedListDummies"),
    None
)]
#[case::object_with_nested_dict_self(
    "object_with_nested_dict_self",
    object("DummyWithNestedDictDummies"),
    None
)]
#[case::nested_array("nested_array", list(object("DummyWithArray")), None)]
#[case::double_nested_array("double_nested_array", list(object("DummyWithNestedArray")), None)]
#[case::dict("dict", Type::dict(None).unwrap(), None)]
#[case::scalar_dict("scalar_dict", dict(Type::int()), None)]
#[case::scalar_dict_list("scalar_dict_list", list(dict(Type::int())), None)]
#[case::scalar_dict_array("scalar_dict_array", Type::array(Some(dict(Type::int())), None, IsList::No).unwrap(), None)]
#[case::object_dict("object_dict", dict(object("DummyWithNameAttributes")), None)]
#[case::nullable_object_dict(
    "nullable_object_dict",
    nullable(dict(object("DummyWithNameAttributes"))),
    None
)]
#[case::object_int_keyed_array("object_int_keyed_array", int_keyed(object("ClassicDummy")), None)]
#[case::object_int_keyed_array_or_dict("object_int_keyed_array_or_dict", Type::union(vec![int_keyed(object("ClassicDummy")), dict(object("ClassicDummy"))]).unwrap(), None)]
#[case::iterable("iterable", Type::iterable(None, None).unwrap(), None)]
#[case::object_iterable("object_iterable", Type::iterable(Some(object("ClassicDummy")), None).unwrap(), None)]
#[case::object("object", object("DummyWithNameAttributes"), None)]
#[case::nullable_object("nullable_object", nullable(object("DummyWithNameAttributes")), None)]
#[case::object_in_object("object_in_object", object("DummyWithOtherDummies"), None)]
#[case::object_with_nullable_repeated_dummies(
    "object_with_nullable_repeated_dummies",
    object("DummyWithNullableRepeatedDummies"),
    None
)]
#[case::object_with_value_transformer(
    "object_with_value_transformer",
    object("DummyWithValueTransformerAttributes"),
    None
)]
#[case::object_with_value_object("object_with_value_object", object("DummyWithDateTimes"), None)]
#[case::self_referencing_object("self_referencing_object", object("SelfReferencingDummy"), None)]
#[case::self_referencing_object_list(
    "self_referencing_object_list",
    object("SelfReferencingDummyList"),
    None
)]
#[case::self_referencing_object_dict(
    "self_referencing_object_dict",
    object("SelfReferencingDummyDict"),
    None
)]
#[case::self_referencing_object_with_collections(
    "self_referencing_object_with_collections",
    object("SelfReferencingDummyWithCollections"),
    None
)]
#[case::object_with_dollar_named_properties(
    "object_with_dollar_named_properties",
    object("DummyWithDollarNamedProperties"),
    None
)]
#[case::object_with_synthetic_properties("object_with_synthetic_properties", object("DummyWithSyntheticProperties"), Some(Arc::new(SyntheticPropertyMetadataLoader) as Arc<dyn PropertyMetadataLoaderInterface>))]
#[case::object_with_mixed_nullable_properties(
    "object_with_mixed_nullable_properties",
    object("DummyWithMixedNullableProperties"),
    None
)]
#[case::union("union", Type::union(vec![Type::int(), list(backed_enum(None)), object("DummyWithNameAttributes")]).unwrap(), None)]
#[case::object_with_union("object_with_union", object("DummyWithUnionProperties"), None)]
fn testGeneratedStreamWriter(
    #[case] fixture: &str,
    #[case] ty: Type,
    #[case] property_metadata_loader: Option<Arc<dyn PropertyMetadataLoaderInterface>>,
) {
    declare();
    let property_metadata_loader = property_metadata_loader.unwrap_or_else(default_loader);
    let generator = StreamWriterGenerator::new(
        property_metadata_loader,
        service_container(vec![(
            "DateTimeInterface".to_owned(),
            value_object(DateTimeValueObjectTransformer),
        )]),
        stream_writers_dir(fixture),
    );
    let expected = std::fs::read_to_string(
        upstream_tests().join(format!("Fixtures/stream_writer/{fixture}.php")),
    )
    .unwrap();
    let path = generator.generate(&ty, &PhpArray::new()).unwrap();
    let actual = std::fs::read_to_string(String::from_utf8(path).unwrap()).unwrap();
    assert_eq!(expected, actual);
}

/// `Type::array($type, Type::int())`.
pub(crate) fn int_keyed(ty: Type) -> Type {
    Type::array(Some(ty), Some(Type::int()), IsList::No).unwrap()
}

fn plain_generator(
    loader: Arc<dyn PropertyMetadataLoaderInterface>,
    case: &str,
) -> StreamWriterGenerator {
    declare();
    StreamWriterGenerator::new(
        loader,
        service_container(Vec::new()),
        stream_writers_dir(case),
    )
}

pub(crate) fn generic_loader() -> Arc<dyn PropertyMetadataLoaderInterface> {
    Arc::new(GenericTypePropertyMetadataLoader::new(
        Arc::new(PropertyMetadataLoader::new(type_resolver())),
        type_context_factory(),
    ))
}

#[track_caller]
pub(crate) fn assert_error(error: &Error, class: &str, message: &str) {
    assert!(error.is_a(class), "{error}");
    assert_eq!(message, error.message());
}

#[test]
fn testDoNotSupportIntersectionType() {
    let generator = plain_generator(
        Arc::new(PropertyMetadataLoader::new(type_resolver())),
        "intersection",
    );
    let ty = Type::intersection(vec![
        Type::object_of("Traversable"),
        Type::object_of("Stringable"),
    ])
    .unwrap();
    let error = generator.generate(&ty, &PhpArray::new()).unwrap_err();
    assert_error(
        &error,
        UNSUPPORTED,
        "Intersection types are not supported (\"Stringable&Traversable\").",
    );
}

#[test]
fn testDoNotSupportEnumType() {
    let generator = plain_generator(
        Arc::new(PropertyMetadataLoader::new(type_resolver())),
        "enum",
    );
    let class = crate::declared::fixture("Enum\\DummyEnum");
    let error = generator
        .generate(&Type::enum_of(&class, None).unwrap(), &PhpArray::new())
        .unwrap_err();
    assert_error(
        &error,
        UNSUPPORTED,
        &format!("\"{class}\" type is not supported."),
    );
}

#[test]
fn testDoNotSupportGrowingGenericTypes() {
    let generator = plain_generator(generic_loader(), "growing");
    let class = model("DummyWithGrowingGenerics");
    let ty = Type::generic(Type::object_of(&class), vec![Type::int()]).unwrap();
    let error = generator.generate(&ty, &PhpArray::new()).unwrap_err();
    assert_error(
        &error,
        UNSUPPORTED,
        &format!(
            "\"{class}\" contains itself with generic types that keep growing, which is not supported."
        ),
    );
}

#[test]
fn testDoNotSupportDoublingGenericTypes() {
    let generator = plain_generator(generic_loader(), "doubling");
    let class = model("DummyWithDoublingGenerics");
    let ty = Type::generic(Type::object_of(&class), vec![Type::int()]).unwrap();
    let error = generator.generate(&ty, &PhpArray::new()).unwrap_err();
    assert_error(
        &error,
        UNSUPPORTED,
        &format!(
            "\"{class}\" contains itself with generic types that keep growing, which is not supported."
        ),
    );
}

/// A stub loader: the same metadata for every class (`willReturn()`).
pub(crate) struct Stub(Metadata);

impl PropertyMetadataLoaderInterface for Stub {
    fn load(&self, _class_name: &str, _options: &PhpArray, _context: &Context) -> Result<Metadata> {
        Ok(self.0.clone())
    }
}

pub(crate) fn stub(
    entries: Vec<(Key, PropertyMetadata)>,
) -> Arc<dyn PropertyMetadataLoaderInterface> {
    let mut metadata = Metadata::default();
    for (key, value) in entries {
        metadata.set(key, value);
    }
    Arc::new(Stub(metadata))
}

#[test]
fn testThrowWhenStreamedNameCannotBeEncoded() {
    let streamed_name = b"invalid\xB1name".to_vec();
    let generator = plain_generator(
        stub(vec![(
            Key::from(php2rs_compatibility_tools::value::PhpString::from(
                streamed_name,
            )),
            PropertyMetadata::new(Some("id".to_owned()), Type::int(), Vec::new()),
        )]),
        "invalid_name",
    );
    let error = generator
        .generate(&object("ClassicDummy"), &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a(RUNTIME), "{error}");
    assert!(
        error.message().contains("Cannot encode \"invalid"),
        "{error}"
    );
}

/// A mock loader that counts its calls and records their contexts.
pub(crate) struct Recording {
    pub(crate) calls: Mutex<Vec<(String, Context)>>,
    pub(crate) answer: fn(&str) -> Metadata,
}

impl PropertyMetadataLoaderInterface for Recording {
    fn load(&self, class_name: &str, _options: &PhpArray, context: &Context) -> Result<Metadata> {
        self.calls
            .lock()
            .unwrap()
            .push((class_name.to_owned(), context.clone()));
        Ok((self.answer)(class_name))
    }
}

#[test]
fn testGenerateRepeatedNullableObjectsOnlyOnce() {
    declare();
    let loader = Arc::new(Recording {
        calls: Mutex::new(Vec::new()),
        answer: |class| {
            let mut metadata = Metadata::default();
            if class == model("DummyWithNullableRepeatedDummies") {
                let classic = nullable(object("ClassicDummy"));
                metadata.set(
                    "first",
                    PropertyMetadata::new(Some("first".to_owned()), classic.clone(), Vec::new()),
                );
                metadata.set(
                    "second",
                    PropertyMetadata::new(Some("second".to_owned()), classic, Vec::new()),
                );
            }
            metadata
        },
    });
    let generator = plain_generator(loader.clone(), "repeated");
    generator
        .generate(
            &object("DummyWithNullableRepeatedDummies"),
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(2, loader.calls.lock().unwrap().len());
}

#[test]
fn testCallPropertyMetadataLoaderWithProperContext() {
    declare();
    let class = "Symfony\\Component\\JsonStreamer\\Tests\\Write\\StreamWriterGeneratorTest";
    symfony_type_info::class_table::declare_class(
        php2rs_compatibility_tools::value::reflection::ClassInfo::new(class),
    );
    let ty = Type::object_of(class);
    let loader = Arc::new(Recording {
        calls: Mutex::new(Vec::new()),
        answer: |_| Metadata::default(),
    });
    let generator = plain_generator(loader.clone(), "context");
    generator.generate(&ty, &PhpArray::new()).unwrap();
    let mut expected = Context::new(ty);
    expected.generated_classes = vec![(class.to_owned(), true)];
    expected.depth = Some(0);
    assert_eq!(
        vec![(class.to_owned(), expected)],
        *loader.calls.lock().unwrap()
    );
}

pub(crate) fn callable(parts: &[&str]) -> Closure {
    let value = if let [name] = parts {
        php2rs_compatibility_tools::value::Value::string(*name)
    } else {
        php2rs_compatibility_tools::value::Value::Array(PhpArray::list(
            parts
                .iter()
                .map(|p| php2rs_compatibility_tools::value::Value::string(*p)),
        ))
    };
    Closure::from_callable(&value).unwrap()
}

#[test]
fn testAcceptsClosureFromNamedCallable() {
    declare();
    symfony_php_classes::register_function("strval", |arguments| {
        Ok(php2rs_compatibility_tools::value::Value::string(
            arguments
                .first()
                .and_then(php2rs_compatibility_tools::value::Value::to_php_string)
                .unwrap_or_default(),
        ))
    });
    let dummy = model("DummyWithValueTransformerAttributes");
    let generator = plain_generator(
        stub(vec![
            (
                Key::from("id"),
                PropertyMetadata::new(
                    Some("id".to_owned()),
                    Type::int(),
                    vec![ValueTransformerRef::Closure(callable(&["strval"]))],
                ),
            ),
            (
                Key::from("range"),
                PropertyMetadata::new(
                    Some("name".to_owned()),
                    Type::string(),
                    vec![ValueTransformerRef::Closure(callable(&[
                        &dummy,
                        "concatRange",
                    ]))],
                ),
            ),
        ]),
        "named_callable",
    );
    let path = generator
        .generate(&object("ClassicDummy"), &PhpArray::new())
        .unwrap();
    let code = std::fs::read_to_string(String::from_utf8(path).unwrap()).unwrap();
    assert!(code.contains("strval("), "{code}");
    assert!(code.contains(&format!("{dummy}::concatRange(")), "{code}");
}

#[test]
fn testRejectsAnonymousClosureValueTransformer() {
    declare();
    let closure = Closure::from_callable(&php2rs_compatibility_tools::value::Value::new_object(
        symfony_php_classes::Callback::new(|arguments| {
            Ok(php2rs_compatibility_tools::value::Value::Int(
                php2rs_compatibility_tools::value::ops::to_int(
                    arguments
                        .first()
                        .unwrap_or(&php2rs_compatibility_tools::value::Value::Null),
                ) + 1,
            ))
        }),
    ))
    .unwrap();
    let generator = plain_generator(
        stub(vec![(
            Key::from("id"),
            PropertyMetadata::new(
                Some("id".to_owned()),
                Type::int(),
                vec![ValueTransformerRef::Closure(closure)],
            ),
        )]),
        "anonymous",
    );
    let error = generator
        .generate(&object("ClassicDummy"), &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a(RUNTIME), "{error}");
    assert!(
        error
            .message()
            .starts_with("Cannot generate accessor for anonymous function \"")
            && error.message().contains("{closure")
            && error.message().ends_with("\"."),
        "{error}"
    );
}

/// The anonymous loader of `testCacheVariantOptionProducesDistinctFiles`:
/// `name` is there with the option `extra`.
struct ExtraLoader;

impl PropertyMetadataLoaderInterface for ExtraLoader {
    fn load(
        &self,
        _class_name: &str,
        options: &PhpArray,
        _context: &Context,
    ) -> php2rs_rustfony_json_streamer::Result<Metadata> {
        let mut properties = Metadata::default();
        properties.set(
            "id",
            PropertyMetadata::new(Some("id".to_owned()), Type::int(), Vec::new()),
        );
        if options
            .get(&Key::from("extra"))
            .is_some_and(Value::is_truthy)
        {
            properties.set(
                "name",
                PropertyMetadata::new(Some("name".to_owned()), Type::string(), Vec::new()),
            );
        }
        Ok(properties)
    }
}

fn ends_with(path: &[u8], suffix: &str) -> bool {
    path.ends_with(suffix.as_bytes())
}

#[test]
fn testCacheVariantOptionProducesDistinctFiles() {
    declare();
    let ty = object("ClassicDummy");
    let generator = StreamWriterGenerator::new(
        Arc::new(ExtraLoader),
        service_container(Vec::new()),
        stream_writers_dir("cache_variant"),
    );

    let default = generator.generate(&ty, &PhpArray::new()).unwrap();
    let variant = generator
        .generate(
            &ty,
            &options(&[
                ("extra", Value::from(true)),
                ("cache_variant", Value::from("jsonld")),
            ]),
        )
        .unwrap();

    assert_ne!(default, variant);
    assert!(ends_with(&default, ".json.php"));
    assert!(ends_with(&variant, ".jsonld.php"));
    let content = |path: Vec<u8>| std::fs::read(String::from_utf8(path).unwrap()).unwrap();
    assert_ne!(content(default), content(variant));
}

#[test]
fn testFilenameIsStableWithoutCacheVariantOption() {
    declare();
    let generator = StreamWriterGenerator::new(
        Arc::new(PropertyMetadataLoader::new(type_resolver())),
        service_container(Vec::new()),
        stream_writers_dir("stable_filename"),
    );
    let ty = object("ClassicDummy");

    let path = generator.generate(&ty, &PhpArray::new()).unwrap();
    assert_eq!(
        path,
        generator
            .generate(
                &ty,
                &options(&[("include_null_properties", Value::from(true))])
            )
            .unwrap()
    );
    assert!(ends_with(&path, ".json.php"));
}

fn assert_invalid_cache_variant(variant: Value) {
    declare();
    let generator = StreamWriterGenerator::new(
        Arc::new(PropertyMetadataLoader::new(type_resolver())),
        service_container(Vec::new()),
        stream_writers_dir("invalid_cache_variant"),
    );
    let ty = object("ClassicDummy");
    let error = generator
        .generate(&ty, &options(&[("cache_variant", variant)]))
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "The \"cache_variant\" option must match \"[a-zA-Z0-9_-]+\"",
    );
}

#[rstest]
#[case::empty(Value::from(""))]
#[case::directory_separator(Value::from("a/b"))]
#[case::parent_directory(Value::from("../../escaped"))]
#[case::dot(Value::from("json.stream"))]
#[case::null_byte(Value::from("json\0evil"))]
#[case::newline(Value::from("json\nld"))]
#[case::trailing_newline(Value::from("jsonld\n"))]
#[case::non_ascii(Value::from("jsonld✓"))]
#[case::array(Value::Array(PhpArray::list([Value::from("a")])))]
#[case::boolean(Value::from(true))]
#[case::integer(Value::from(1))]
fn testCacheVariantOptionRejectsInvalidValues(#[case] variant: Value) {
    assert_invalid_cache_variant(variant);
}
