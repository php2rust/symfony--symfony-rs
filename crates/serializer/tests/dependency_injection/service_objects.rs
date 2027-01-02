//! The constructors of the serializer services
//! ([`php2rs_rustfony_serializer::dependency_injection::service_objects`]), with
//! the arguments `FrameworkBundle`'s `serializer.php` and the
//! `SerializerPass` give them.
//!
//! Upstream: none

use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::dependency_injection::register_classes;
use php2rs_rustfony_serializer::dependency_injection::service_objects::{
    ARRAY_DENORMALIZER, ATTRIBUTE_LOADER, CLASS_DISCRIMINATOR_FROM_CLASS_METADATA,
    CLASS_METADATA_FACTORY, CONSTRAINT_VIOLATION_LIST_NORMALIZER, CUSTOM_NORMALIZER,
    ComponentObject, DATE_INTERVAL_NORMALIZER, DATE_TIME_NORMALIZER, DATE_TIME_ZONE_NORMALIZER,
    FORM_ERROR_NORMALIZER, JSON_ENCODER, LOADER_CHAIN, METADATA_AWARE_NAME_CONVERTER,
    MIME_MESSAGE_NORMALIZER, NUMBER_NORMALIZER, OBJECT_NORMALIZER, PROPERTY_NORMALIZER, SERIALIZER,
    UID_NORMALIZER, XML_ENCODER,
};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_property_access::dependency_injection as property_access_dependency_injection;

pub(super) fn registry() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    property_access_dependency_injection::register_classes(&mut registry);
    register_classes(&mut registry);
    registry
}

pub(super) fn construct(
    registry: &ClassRegistry,
    class: &str,
    arguments: &PhpArray,
) -> Result<Value, String> {
    registry
        .class(class)
        .unwrap()
        .constructor
        .as_ref()
        .unwrap()
        .call(arguments)
        .map_err(|e| e.to_string())
}

/// The `serializer` service as `FrameworkBundle` wires it: the attribute
/// loader in a loader chain, the metadata factory, the metadata aware
/// name converter, the discriminator resolver, the object normalizer, the
/// array denormalizer and the JSON encoder.
fn serializer(registry: &ClassRegistry) -> Value {
    let attribute_loader = construct(
        registry,
        ATTRIBUTE_LOADER,
        &php_array![true, PhpArray::new()],
    )
    .unwrap();
    let chain = construct(
        registry,
        LOADER_CHAIN,
        &php_array![php_array![attribute_loader]],
    )
    .unwrap();
    let factory = construct(registry, CLASS_METADATA_FACTORY, &php_array![chain]).unwrap();
    let name_converter = construct(
        registry,
        METADATA_AWARE_NAME_CONVERTER,
        &php_array![factory.clone()],
    )
    .unwrap();
    let resolver = construct(
        registry,
        CLASS_DISCRIMINATOR_FROM_CLASS_METADATA,
        &php_array![factory.clone()],
    )
    .unwrap();
    let accessor = construct(
        registry,
        property_access_dependency_injection::CLASS,
        &php_array![0 => 3, 1 => 2],
    )
    .unwrap();
    let object = construct(
        registry,
        OBJECT_NORMALIZER,
        &php_array![
            factory,
            name_converter,
            accessor,
            Value::Null,
            resolver,
            Value::Null,
            PhpArray::new(),
            Value::Null,
        ],
    )
    .unwrap();
    let array = construct(registry, ARRAY_DENORMALIZER, &PhpArray::new()).unwrap();
    let json = construct(registry, JSON_ENCODER, &PhpArray::new()).unwrap();
    construct(
        registry,
        SERIALIZER,
        &php_array![php_array![array, object], php_array![json], PhpArray::new()],
    )
    .unwrap()
}

#[test]
fn the_service_serializes_and_deserializes_objects() {
    let registry = registry();
    let service = serializer(&registry);
    let object = service.as_object().unwrap();
    assert!(object.instance_of("Symfony\\Component\\Serializer\\SerializerInterface"));
    assert!(object.instance_of("Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface"));
    assert!(object.instance_of("Symfony\\Component\\Serializer\\Encoder\\DecoderInterface"));

    let component = ComponentObject::of(&service).unwrap();
    let serializer = component.as_serializer().unwrap();
    let data = StdClass::object(php_array!["foo" => "bar"]);
    let json = serializer
        .serialize(&data, "json", &PhpArray::new())
        .unwrap();
    assert_eq!(json.to_string_lossy(), r#"{"foo":"bar"}"#);

    let list = serializer
        .deserialize(
            &Value::from(r#"[{"foo":"a"},{"foo":"b"}]"#),
            "stdClass[]",
            "json",
            &PhpArray::new(),
        )
        .unwrap();
    // As in PHP (checked with symfony/serializer 8.1.13): with a metadata
    // factory, a stdClass has no allowed attributes, so the objects are
    // empty.
    let Value::Array(list) = list else {
        panic!("an array");
    };
    let objects: Vec<(String, usize)> = list
        .values()
        .map(|item| {
            let object = item.as_object().unwrap();
            (object.class().to_owned(), object.properties().len())
        })
        .collect();
    assert_eq!(
        objects,
        [("stdClass".to_owned(), 0), ("stdClass".to_owned(), 0)]
    );
}

#[test]
fn a_normalizer_that_is_not_ported_is_refused() {
    let registry = registry();
    let error = construct(
        &registry,
        SERIALIZER,
        &php_array![
            php_array![StdClass::object(PhpArray::new())],
            PhpArray::new()
        ],
    )
    .unwrap_err();
    assert!(
        error.contains("takes no stdClass as $normalizers"),
        "{error}"
    );
}

#[test]
fn the_date_time_normalizers_take_their_default_context() {
    let registry = registry();
    let service = construct(
        &registry,
        DATE_TIME_NORMALIZER,
        &php_array!["$defaultContext" => php_array!["datetime_format" => "Y-m-d"]],
    )
    .unwrap();
    let component = ComponentObject::of(&service).unwrap();
    let normalizer = component.as_normalizer().unwrap();
    let timezone = DateTimeZone::new("UTC").unwrap();
    let date =
        DateTime::object(DateTimeImmutable::new("2016-01-01 12:00:00", Some(&timezone)).unwrap());
    assert_eq!(
        normalizer.normalize(&date, None, &PhpArray::new()).unwrap(),
        Value::from("2016-01-01")
    );

    let service = construct(&registry, DATE_TIME_ZONE_NORMALIZER, &PhpArray::new()).unwrap();
    let component = ComponentObject::of(&service).unwrap();
    let denormalizer = component.as_denormalizer().unwrap();
    let zone = denormalizer
        .denormalize(
            Value::from("Europe/Paris"),
            "DateTimeZone",
            None,
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(
        component
            .as_normalizer()
            .unwrap()
            .normalize(&zone, None, &PhpArray::new())
            .unwrap(),
        Value::from("Europe/Paris")
    );
}

#[test]
fn the_xml_encoder_takes_its_default_context() {
    let registry = registry();
    let service = construct(
        &registry,
        XML_ENCODER,
        &php_array!["$defaultContext" => php_array!["xml_root_node_name" => "root"]],
    )
    .unwrap();
    let component = ComponentObject::of(&service).unwrap();
    let encoded = component
        .as_encoder()
        .unwrap()
        .encode(&Value::from("a"), "xml", &PhpArray::new())
        .unwrap();
    assert_eq!(
        encoded.as_bytes(),
        b"<?xml version=\"1.0\"?>\n<root>a</root>\n"
    );

    let service = construct(&registry, CUSTOM_NORMALIZER, &PhpArray::new()).unwrap();
    let component = ComponentObject::of(&service).unwrap();
    assert!(component.as_normalizer().is_some());
    assert!(component.as_denormalizer().is_some());
}

#[test]
fn the_number_and_date_interval_normalizers_have_constructors() {
    let registry = registry();
    let service = construct(&registry, NUMBER_NORMALIZER, &PhpArray::new()).unwrap();
    let component = ComponentObject::of(&service).unwrap();
    let number = component
        .as_denormalizer()
        .unwrap()
        .denormalize(Value::from("1.5"), "BcMath\\Number", None, &PhpArray::new())
        .unwrap();
    assert_eq!(
        component
            .as_normalizer()
            .unwrap()
            .normalize(&number, None, &PhpArray::new())
            .unwrap(),
        Value::from("1.5")
    );

    let service = construct(
        &registry,
        DATE_INTERVAL_NORMALIZER,
        &php_array!["$defaultContext" => php_array!["dateinterval_format" => "%d days"]],
    )
    .unwrap();
    let component = ComponentObject::of(&service).unwrap();
    let interval = Value::new_object(
        php2rs_compatibility_tools::value::date_interval::DateInterval::new(b"P3D")
            .unwrap()
            .unwrap(),
    );
    assert_eq!(
        component
            .as_normalizer()
            .unwrap()
            .normalize(&interval, None, &PhpArray::new())
            .unwrap(),
        Value::from("3 days")
    );
}

#[test]
fn the_constraint_violation_list_normalizer_takes_its_default_context() {
    let registry = registry();
    let service = construct(
        &registry,
        CONSTRAINT_VIOLATION_LIST_NORMALIZER,
        &php_array!["$defaultContext" => php_array!["title" => "Oops"]],
    )
    .unwrap();
    let component = ComponentObject::of(&service).unwrap();
    let list = symfony_validator::constraint_violation_list::ListObject::value(
        symfony_validator::ConstraintViolationList::new(),
    );
    assert_eq!(
        component
            .as_normalizer()
            .unwrap()
            .normalize(&list, None, &PhpArray::new())
            .unwrap(),
        Value::Array(php_array![
            "type" => "https://symfony.com/errors/validation",
            "title" => "Oops",
            "violations" => PhpArray::new(),
        ])
    );
}

/// A uid object: `AbstractUid` with its string forms.
#[derive(Debug)]
struct Uid;

impl php2rs_compatibility_tools::value::PhpObject for Uid {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Uid\\UuidV4"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Symfony\\Component\\Uid\\AbstractUid"
    }

    fn to_php_string(&self) -> Option<php2rs_compatibility_tools::value::PhpString> {
        Some("9b7541de-6f87-43ae-ad1c-e5e6b2f5e5a1".into())
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        (name == "toBase58").then(|| Ok(Value::from("LCJtDQ4rWvWBjRp2HdvV8N")))
    }
}

#[test]
fn the_form_error_uid_property_and_mime_message_normalizers_have_constructors() {
    let registry = registry();

    let service = construct(&registry, FORM_ERROR_NORMALIZER, &PhpArray::new()).unwrap();
    assert!(
        ComponentObject::of(&service)
            .unwrap()
            .as_normalizer()
            .is_some()
    );

    let service = construct(
        &registry,
        UID_NORMALIZER,
        &php_array!["$defaultContext" => php_array!["uid_normalization_format" => "base58"]],
    )
    .unwrap();
    assert_eq!(
        Value::from("LCJtDQ4rWvWBjRp2HdvV8N"),
        ComponentObject::of(&service)
            .unwrap()
            .as_normalizer()
            .unwrap()
            .normalize(&Value::new_object(Uid), None, &PhpArray::new())
            .unwrap()
    );

    let property = construct(
        &registry,
        PROPERTY_NORMALIZER,
        &php_array![
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null
        ],
    )
    .unwrap();
    let object = StdClass::object(php_array!["a" => 1]);
    let normalizer = ComponentObject::of(&property).unwrap();
    assert!(
        !normalizer
            .as_normalizer()
            .unwrap()
            .supports_normalization(&object, None, &PhpArray::new())
            .unwrap(),
        "stdClass has no declared property"
    );

    let service = construct(&registry, MIME_MESSAGE_NORMALIZER, &php_array![property]).unwrap();
    assert_eq!(
        "Symfony\\Component\\Serializer\\Normalizer\\MimeMessageNormalizer",
        ComponentObject::of(&service).unwrap().debug_type()
    );
    let error =
        construct(&registry, MIME_MESSAGE_NORMALIZER, &php_array![Value::Null]).unwrap_err();
    assert!(error.contains("MimeMessageNormalizer"), "{error}");
}

#[test]
fn the_normalizer_of_getters_has_a_constructor() {
    use php2rs_rustfony_serializer::dependency_injection::service_objects::GET_SET_METHOD_NORMALIZER;

    let service = construct(&registry(), GET_SET_METHOD_NORMALIZER, &PhpArray::new()).unwrap();
    let component = ComponentObject::of(&service).unwrap();
    assert_eq!(GET_SET_METHOD_NORMALIZER, component.debug_type());
    let object = StdClass::object(php_array!["a" => 1]);
    let supports =
        component
            .as_normalizer()
            .unwrap()
            .supports_normalization(&object, None, &PhpArray::new());
    assert!(!supports.unwrap(), "stdClass has no getter");
}

#[test]
fn the_data_uri_normalizer_has_a_constructor() {
    use php2rs_rustfony_serializer::dependency_injection::service_objects::DATA_URI_NORMALIZER;

    let registry = registry();
    let service = construct(&registry, DATA_URI_NORMALIZER, &php_array![Value::Null]).unwrap();
    let denormalizer = ComponentObject::of(&service).unwrap();
    assert!(
        denormalizer
            .as_denormalizer()
            .unwrap()
            .supports_denormalization(&Value::Null, "SplFileObject", None, &PhpArray::new())
            .unwrap()
    );
}
