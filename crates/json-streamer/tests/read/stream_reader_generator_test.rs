//! Port of symfony/json-streamer Tests/Read/StreamReaderGeneratorTest.php.
//!
//! Each case writes to a directory of its own (upstream's tests share one
//! and run one at a time).
//!
//! Upstream: symfony/json-streamer Tests/Read/StreamReaderGeneratorTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_json_streamer::mapping::read::AttributePropertyMetadataLoader;
use php2rs_rustfony_json_streamer::mapping::{
    Context, GenericTypePropertyMetadataLoader, Metadata, PropertyMetadata, PropertyMetadataLoader,
    PropertyMetadataLoaderInterface, ValueTransformerRef,
};
use php2rs_rustfony_json_streamer::php::Closure;
use php2rs_rustfony_json_streamer::read::StreamReaderGenerator;
use php2rs_rustfony_json_streamer::transformer::DateTimeValueObjectTransformer;
use rstest::rstest;
use symfony_type_info::Type;

use crate::declared::{declare, fixture, model, upstream_tests};
use crate::fixtures::{
    DivideStringAndCastToIntValueTransformer, StringToBooleanValueTransformer,
    SyntheticPropertyMetadataLoader, UnsupportedStreamValueTypeObjectTransformer, property,
    service_container, transformer_class, value_object,
};
use crate::mapping::type_resolver;
use crate::support::{assert_invalid_argument, options};
use crate::write::stream_writer_generator_test::{
    Recording, assert_error, backed_enum, callable, dict, generic_loader, list, nullable, object,
    stub, type_context_factory,
};

const UNSUPPORTED: &str = "Symfony\\Component\\JsonStreamer\\Exception\\UnsupportedException";
const RUNTIME: &str = "Symfony\\Component\\JsonStreamer\\Exception\\RuntimeException";
const LOGIC: &str = "Symfony\\Component\\JsonStreamer\\Exception\\LogicException";

/// `sys_get_temp_dir().'/symfony_json_streamer_test/stream_reader'`, one
/// per case, emptied.
fn stream_readers_dir(case: &str) -> String {
    let dir = std::env::temp_dir()
        .join("symfony_json_streamer_test")
        .join("stream_reader")
        .join(case);
    let _ = std::fs::remove_dir_all(&dir);
    dir.to_string_lossy().into_owned()
}

fn default_loader() -> Arc<dyn PropertyMetadataLoaderInterface> {
    Arc::new(GenericTypePropertyMetadataLoader::new(
        Arc::new(AttributePropertyMetadataLoader::new(
            Arc::new(PropertyMetadataLoader::new(type_resolver())),
            service_container(vec![
                (
                    transformer_class("DivideStringAndCastToIntValueTransformer"),
                    property(DivideStringAndCastToIntValueTransformer),
                ),
                (
                    transformer_class("StringToBooleanValueTransformer"),
                    property(StringToBooleanValueTransformer),
                ),
            ]),
            type_resolver(),
        )),
        type_context_factory(),
    ))
}

fn read(generator: &StreamReaderGenerator, ty: &Type, decode_from_stream: bool) -> String {
    let path = generator
        .generate(ty, decode_from_stream, &PhpArray::new())
        .unwrap();
    std::fs::read_to_string(String::from_utf8(path).unwrap()).unwrap()
}

#[rstest]
#[case::scalar("scalar", Type::int(), None)]
#[case::mixed("mixed", Type::mixed(), None)]
#[case::null("null", Type::null(), None)]
#[case::float("float", Type::float(), None)]
#[case::backed_enum("backed_enum", backed_enum(None), None)]
#[case::nullable_backed_enum("nullable_backed_enum", nullable(backed_enum(None)), None)]
#[case::list("list", Type::list(None).unwrap(), None)]
#[case::float_list("float_list", list(Type::float()), None)]
#[case::object_list("object_list", list(object("ClassicDummy")), None)]
#[case::nullable_object_list("nullable_object_list", nullable(list(object("ClassicDummy"))), None)]
#[case::array_shape("array_shape", Type::array_shape(vec![(Key::from("id"), Type::int().into()), (Key::from("name"), Type::string().into())], true, None, None).unwrap(), None)]
#[case::dict("dict", Type::dict(None).unwrap(), None)]
#[case::object_dict("object_dict", dict(object("ClassicDummy")), None)]
#[case::nullable_object_dict("nullable_object_dict", nullable(dict(object("ClassicDummy"))), None)]
#[case::iterable("iterable", Type::iterable(None, None).unwrap(), None)]
#[case::object_iterable("object_iterable", Type::iterable(Some(object("ClassicDummy")), None).unwrap(), None)]
#[case::object("object", object("ClassicDummy"), None)]
#[case::nullable_object("nullable_object", nullable(object("ClassicDummy")), None)]
#[case::object_in_object("object_in_object", object("DummyWithOtherDummies"), None)]
#[case::object_with_nullable_repeated_dummies(
    "object_with_nullable_repeated_dummies",
    object("DummyWithNullableRepeatedDummies"),
    None
)]
#[case::object_with_nullable_properties(
    "object_with_nullable_properties",
    object("DummyWithNullableProperties"),
    None
)]
#[case::object_with_value_transformer(
    "object_with_value_transformer",
    object("DummyWithValueTransformerAttributes"),
    None
)]
#[case::object_with_value_object("object_with_value_object", object("DummyWithDateTimes"), None)]
#[case::object_with_backed_enum_value_transformer(
    "object_with_backed_enum_value_transformer",
    object("DummyWithBackedEnumValueTransformer"),
    None
)]
#[case::union_list("union_list", list(Type::union(vec![object("ClassicDummy"), list(Type::int()), Type::null()]).unwrap()), None)]
#[case::object_with_dummies_and_dummy(
    "object_with_dummies_and_dummy",
    object("DummyWithDummiesAndDummy"),
    None
)]
#[case::object_with_dummy_and_dummies(
    "object_with_dummy_and_dummies",
    object("DummyWithDummyAndDummies"),
    None
)]
#[case::self_referencing_object_iterable(
    "self_referencing_object_iterable",
    object("SelfReferencingDummyIterable"),
    None
)]
#[case::self_referencing_object("self_referencing_object", object("SelfReferencingDummy"), None)]
#[case::self_referencing_object_list(
    "self_referencing_object_list",
    object("SelfReferencingDummyList"),
    None
)]
#[case::self_referencing_object_with_union(
    "self_referencing_object_with_union",
    object("SelfReferencingDummyWithUnion"),
    None
)]
#[case::object_with_synthetic_properties("object_with_synthetic_properties", object("DummyWithSyntheticProperties"), Some(Arc::new(SyntheticPropertyMetadataLoader) as Arc<dyn PropertyMetadataLoaderInterface>))]
#[case::union("union", Type::union(vec![Type::int(), list(backed_enum(None)), object("DummyWithNameAttributes")]).unwrap(), None)]
#[case::object_with_union("object_with_union", object("DummyWithUnionProperties"), None)]
#[case::union_with_float("union_with_float", Type::union(vec![Type::float(), object("ClassicDummy")]).unwrap(), None)]
#[case::union_with_backed_enum_and_float("union_with_backed_enum_and_float", Type::union(vec![backed_enum(None), Type::float()]).unwrap(), None)]
fn testGeneratedStreamReader(
    #[case] fixture: &str,
    #[case] ty: Type,
    #[case] property_metadata_loader: Option<Arc<dyn PropertyMetadataLoaderInterface>>,
) {
    declare();
    let property_metadata_loader = property_metadata_loader.unwrap_or_else(default_loader);
    let generator = StreamReaderGenerator::new(
        property_metadata_loader,
        service_container(vec![(
            "DateTimeInterface".to_owned(),
            value_object(DateTimeValueObjectTransformer),
        )]),
        stream_readers_dir(fixture),
    );
    let fixtures = upstream_tests().join("Fixtures/stream_reader");
    let expected = std::fs::read_to_string(fixtures.join(format!("{fixture}.php"))).unwrap();
    assert_eq!(expected, read(&generator, &ty, false));
    let expected = std::fs::read_to_string(fixtures.join(format!("{fixture}.stream.php"))).unwrap();
    assert_eq!(expected, read(&generator, &ty, true));
}

fn plain_generator(
    loader: Arc<dyn PropertyMetadataLoaderInterface>,
    case: &str,
) -> StreamReaderGenerator {
    declare();
    StreamReaderGenerator::new(
        loader,
        service_container(Vec::new()),
        stream_readers_dir(case),
    )
}

fn plain_loader() -> Arc<dyn PropertyMetadataLoaderInterface> {
    Arc::new(PropertyMetadataLoader::new(type_resolver()))
}

#[test]
fn testDoNotSupportIntersectionType() {
    let generator = plain_generator(plain_loader(), "intersection");
    let ty = Type::intersection(vec![
        Type::object_of("Traversable"),
        Type::object_of("Stringable"),
    ])
    .unwrap();
    let error = generator
        .generate(&ty, false, &PhpArray::new())
        .unwrap_err();
    assert_error(
        &error,
        UNSUPPORTED,
        "Intersection types are not supported (\"Stringable&Traversable\").",
    );
}

#[test]
fn testDoNotSupportEnumType() {
    let generator = plain_generator(plain_loader(), "enum");
    let class = fixture("Enum\\DummyEnum");
    let error = generator
        .generate(
            &Type::enum_of(&class, None).unwrap(),
            false,
            &PhpArray::new(),
        )
        .unwrap_err();
    assert_error(
        &error,
        UNSUPPORTED,
        &format!("\"{class}\" type is not supported."),
    );
}

#[test]
fn testDoNotSupportNonScalarValueObjectValueType() {
    declare();
    let class = model("DummyWithValueObjects");
    let generator = StreamReaderGenerator::new(
        plain_loader(),
        service_container(vec![(
            class.clone(),
            value_object(UnsupportedStreamValueTypeObjectTransformer),
        )]),
        stream_readers_dir("non_scalar_value_object"),
    );
    let ty = Type::union(vec![Type::object_of(&class), Type::int()]).unwrap();
    let error = generator
        .generate(&ty, false, &PhpArray::new())
        .unwrap_err();
    assert_error(
        &error,
        LOGIC,
        &format!(
            "Expected \"{}\" stream value type to be one of \"int\", \"float\", \"bool\", \"true\", \"false\", \"string\", \"null\", but got \"mixed\".",
            transformer_class("UnsupportedStreamValueTypeObjectTransformer")
        ),
    );
}

#[test]
fn testDoNotSupportGrowingGenericTypes() {
    let generator = plain_generator(generic_loader(), "growing");
    let class = model("DummyWithGrowingGenerics");
    let ty = Type::generic(Type::object_of(&class), vec![Type::int()]).unwrap();
    let error = generator
        .generate(&ty, false, &PhpArray::new())
        .unwrap_err();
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
    let error = generator
        .generate(&ty, false, &PhpArray::new())
        .unwrap_err();
    assert_error(
        &error,
        UNSUPPORTED,
        &format!(
            "\"{class}\" contains itself with generic types that keep growing, which is not supported."
        ),
    );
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
            false,
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(2, loader.calls.lock().unwrap().len());
}

#[test]
fn testCallPropertyMetadataLoaderWithProperContext() {
    declare();
    let class = "Symfony\\Component\\JsonStreamer\\Tests\\Read\\StreamReaderGeneratorTest";
    symfony_type_info::class_table::declare_class(
        php2rs_compatibility_tools::value::reflection::ClassInfo::new(class),
    );
    let ty = Type::object_of(class);
    let loader = Arc::new(Recording {
        calls: Mutex::new(Vec::new()),
        answer: |_| Metadata::default(),
    });
    let generator = plain_generator(loader.clone(), "context");
    generator.generate(&ty, false, &PhpArray::new()).unwrap();
    let mut expected = Context::new(ty);
    expected.generated_classes = vec![(class.to_owned(), true)];
    assert_eq!(
        vec![(class.to_owned(), expected)],
        *loader.calls.lock().unwrap()
    );
}

#[test]
fn testStreamedNameIsEscapedInGeneratedReader() {
    let generator = plain_generator(
        stub(vec![(
            Key::from("weird'name"),
            PropertyMetadata::new(Some("id".to_owned()), Type::int(), Vec::new()),
        )]),
        "escaped_name",
    );
    for decode_from_stream in [false, true] {
        let code = read(&generator, &object("ClassicDummy"), decode_from_stream);
        assert!(!code.contains("'weird'name'"), "{code}");
        assert!(code.contains("'weird\\'name'"), "{code}");
    }
}

#[test]
fn testAcceptsClosureFromNamedCallable() {
    declare();
    symfony_php_classes::register_function("intval", |arguments| {
        Ok(php2rs_compatibility_tools::value::Value::Int(
            php2rs_compatibility_tools::value::ops::to_int(
                arguments
                    .first()
                    .unwrap_or(&php2rs_compatibility_tools::value::Value::Null),
            ),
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
                    vec![ValueTransformerRef::Closure(callable(&["intval"]))],
                ),
            ),
            (
                Key::from("range"),
                PropertyMetadata::new(
                    Some("id".to_owned()),
                    Type::string(),
                    vec![ValueTransformerRef::Closure(callable(&[
                        &dummy,
                        "explodeRange",
                    ]))],
                ),
            ),
        ]),
        "named_callable",
    );
    for decode_from_stream in [false, true] {
        let code = read(&generator, &object("ClassicDummy"), decode_from_stream);
        assert!(code.contains("intval("), "{code}");
        assert!(code.contains(&format!("{dummy}::explodeRange(")), "{code}");
    }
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
        .generate(&object("ClassicDummy"), false, &PhpArray::new())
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

/// Upstream requires each file and checks that it gives a callable. The
/// files PHP generated, required and checked are recorded
/// (`scripts/record.sh json-streamer-generated`); the generated files are
/// the same, byte for byte.
#[test]
fn testStreamedNameWithTrailingBackslashProducesValidPhp() {
    let recorded: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/generated.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let generator = plain_generator(
        stub(vec![(
            Key::from("name\\"),
            PropertyMetadata::new(Some("id".to_owned()), Type::int(), Vec::new()),
        )]),
        "trailing_backslash",
    );
    for (key, decode_from_stream) in [("string", false), ("stream", true)] {
        let code = read(&generator, &object("ClassicDummy"), decode_from_stream);
        assert_eq!(recorded["trailing_backslash"][key].as_str().unwrap(), code);
    }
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
    let generator = StreamReaderGenerator::new(
        Arc::new(ExtraLoader),
        service_container(Vec::new()),
        stream_readers_dir("cache_variant"),
    );

    let default = generator.generate(&ty, false, &PhpArray::new()).unwrap();
    let variant = generator
        .generate(
            &ty,
            false,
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
    let generator = StreamReaderGenerator::new(
        Arc::new(PropertyMetadataLoader::new(type_resolver())),
        service_container(Vec::new()),
        stream_readers_dir("stable_filename"),
    );
    let ty = object("ClassicDummy");

    let path = generator.generate(&ty, false, &PhpArray::new()).unwrap();
    assert_eq!(
        path,
        generator
            .generate(
                &ty,
                false,
                &options(&[("include_null_properties", Value::from(true))])
            )
            .unwrap()
    );
    assert!(ends_with(&path, ".json.php"));
    let stream = generator.generate(&ty, true, &PhpArray::new()).unwrap();
    assert!(ends_with(&stream, ".json.stream.php"));
}

fn assert_invalid_cache_variant(variant: Value) {
    declare();
    let generator = StreamReaderGenerator::new(
        Arc::new(PropertyMetadataLoader::new(type_resolver())),
        service_container(Vec::new()),
        stream_readers_dir("invalid_cache_variant"),
    );
    let ty = object("ClassicDummy");
    let error = generator
        .generate(&ty, false, &options(&[("cache_variant", variant)]))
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

#[test]
fn testCacheVariantOptionCannotShadowTheStreamMarker() {
    assert_invalid_cache_variant(Value::from("json.stream"));
}
