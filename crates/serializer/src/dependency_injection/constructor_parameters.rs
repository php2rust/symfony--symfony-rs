//! The constructor parameters of the serializer services, as PHP reflects
//! them: a container finds a named argument (`$sharedCacheKey`) and a
//! binding (`array $defaultContext`) by them.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, MethodMetadata, ParameterMetadata,
};

/// A parameter's default value.
#[derive(Debug, Clone, Copy)]
enum DefaultValue {
    Required,
    Null,
    EmptyArray,
    Bool(bool),
    Text(&'static str),
}

use DefaultValue::{Bool, EmptyArray, Null, Required, Text};

type Parameter = (&'static str, &'static str, DefaultValue);

/// The parameters of `__construct()`, by class. A class that is not here
/// has no constructor.
const PARAMETERS: &[(&str, &[Parameter])] = &[
    (
        "Symfony\\Component\\Serializer\\Serializer",
        &[
            ("normalizers", "array", EmptyArray),
            ("encoders", "array", EmptyArray),
            ("defaultContext", "array", EmptyArray),
            ("sharedCacheKey", "?string", Null),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\ObjectNormalizer",
        &[
            (
                "classMetadataFactory",
                "?Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface",
                Null,
            ),
            (
                "nameConverter",
                "?Symfony\\Component\\Serializer\\NameConverter\\NameConverterInterface",
                Null,
            ),
            (
                "propertyAccessor",
                "?Symfony\\Component\\PropertyAccess\\PropertyAccessorInterface",
                Null,
            ),
            (
                "propertyTypeExtractor",
                "?Symfony\\Component\\PropertyInfo\\PropertyTypeExtractorInterface",
                Null,
            ),
            (
                "classDiscriminatorResolver",
                "?Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorResolverInterface",
                Null,
            ),
            ("objectClassResolver", "?callable", Null),
            ("defaultContext", "array", EmptyArray),
            (
                "propertyInfoExtractor",
                "?Symfony\\Component\\PropertyInfo\\PropertyInfoExtractorInterface",
                Null,
            ),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\DateTimeNormalizer",
        &[("defaultContext", "array", EmptyArray)],
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\JsonSerializableNormalizer",
        &[
            (
                "classMetadataFactory",
                "?Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface",
                Null,
            ),
            (
                "nameConverter",
                "?Symfony\\Component\\Serializer\\NameConverter\\NameConverterInterface",
                Null,
            ),
            ("defaultContext", "array", EmptyArray),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\ProblemNormalizer",
        &[
            ("debug", "bool", Bool(false)),
            ("defaultContext", "array", EmptyArray),
            (
                "translator",
                "?Symfony\\Contracts\\Translation\\TranslatorInterface",
                Null,
            ),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\TranslatableNormalizer",
        &[
            (
                "translator",
                "Symfony\\Contracts\\Translation\\TranslatorInterface",
                Required,
            ),
            ("defaultContext", "array", EmptyArray),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\UnwrappingDenormalizer",
        &[(
            "propertyAccessor",
            "?Symfony\\Component\\PropertyAccess\\PropertyAccessorInterface",
            Null,
        )],
    ),
    (
        "Symfony\\Component\\Serializer\\Encoder\\JsonEncoder",
        &[
            (
                "encodingImpl",
                "?Symfony\\Component\\Serializer\\Encoder\\JsonEncode",
                Null,
            ),
            (
                "decodingImpl",
                "?Symfony\\Component\\Serializer\\Encoder\\JsonDecode",
                Null,
            ),
            ("defaultContext", "array", EmptyArray),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Encoder\\CsvEncoder",
        &[("defaultContext", "array", EmptyArray)],
    ),
    (
        "Symfony\\Component\\Serializer\\Encoder\\XmlEncoder",
        &[("defaultContext", "array", EmptyArray)],
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\DateIntervalNormalizer",
        &[("defaultContext", "array", EmptyArray)],
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\ConstraintViolationListNormalizer",
        &[
            ("defaultContext", "array", EmptyArray),
            (
                "nameConverter",
                "?Symfony\\Component\\Serializer\\NameConverter\\NameConverterInterface",
                Null,
            ),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\UidNormalizer",
        &[("defaultContext", "array", EmptyArray)],
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\DataUriNormalizer",
        &[(
            "mimeTypeGuesser",
            "?Symfony\\Component\\Mime\\MimeTypeGuesserInterface",
            Null,
        )],
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\PropertyNormalizer",
        &[
            (
                "classMetadataFactory",
                "?Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface",
                Null,
            ),
            (
                "nameConverter",
                "?Symfony\\Component\\Serializer\\NameConverter\\NameConverterInterface",
                Null,
            ),
            (
                "propertyTypeExtractor",
                "?Symfony\\Component\\PropertyInfo\\PropertyTypeExtractorInterface",
                Null,
            ),
            (
                "classDiscriminatorResolver",
                "?Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorResolverInterface",
                Null,
            ),
            ("objectClassResolver", "?callable", Null),
            ("defaultContext", "array", EmptyArray),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Normalizer\\MimeMessageNormalizer",
        &[(
            "normalizer",
            "Symfony\\Component\\Serializer\\Normalizer\\PropertyNormalizer",
            Required,
        )],
    ),
    (
        "Symfony\\Component\\Serializer\\Encoder\\YamlEncoder",
        &[
            ("dumper", "?Symfony\\Component\\Yaml\\Dumper", Null),
            ("parser", "?Symfony\\Component\\Yaml\\Parser", Null),
            ("defaultContext", "array", EmptyArray),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactory",
        &[(
            "loader",
            "Symfony\\Component\\Serializer\\Mapping\\Loader\\LoaderInterface",
            Required,
        )],
    ),
    (
        "Symfony\\Component\\Serializer\\Mapping\\Factory\\SharedClassMetadataFactory",
        &[
            (
                "decorated",
                "Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface",
                Required,
            ),
            ("key", "string", Required),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Mapping\\Loader\\LoaderChain",
        &[
            ("loaders", "array", Required),
            ("mappedClasses", "array", EmptyArray),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Mapping\\Factory\\CacheClassMetadataFactory",
        &[
            (
                "decorated",
                "Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface",
                Required,
            ),
            (
                "cacheItemPool",
                "Psr\\Cache\\CacheItemPoolInterface",
                Required,
            ),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Mapping\\Loader\\AttributeLoader",
        &[
            ("allowAnyClass", "bool", Bool(true)),
            ("mappedClasses", "array", EmptyArray),
            ("discriminatorMapTypes", "?array", Null),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Mapping\\Loader\\YamlFileLoader",
        &[("file", "string", Required)],
    ),
    (
        "Symfony\\Component\\Serializer\\Mapping\\Loader\\XmlFileLoader",
        &[("file", "string", Required)],
    ),
    (
        "Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorFromClassMetadata",
        &[(
            "classMetadataFactory",
            "Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface",
            Required,
        )],
    ),
    (
        "Symfony\\Component\\Serializer\\NameConverter\\CamelCaseToSnakeCaseNameConverter",
        &[
            ("attributes", "?array", Null),
            ("lowerCamelCase", "bool", Bool(true)),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\NameConverter\\SnakeCaseToCamelCaseNameConverter",
        &[
            ("attributes", "?array", Null),
            ("lowerCamelCase", "bool", Bool(true)),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\NameConverter\\MetadataAwareNameConverter",
        &[
            (
                "metadataFactory",
                "Symfony\\Component\\Serializer\\Mapping\\Factory\\ClassMetadataFactoryInterface",
                Required,
            ),
            (
                "fallbackNameConverter",
                "?Symfony\\Component\\Serializer\\NameConverter\\NameConverterInterface",
                Null,
            ),
            ("sharedCacheKey", "?string", Null),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Debug\\TraceableNormalizer",
        &[
            (
                "normalizer",
                "Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface|Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface",
                Required,
            ),
            (
                "dataCollector",
                "Symfony\\Component\\Serializer\\DataCollector\\SerializerDataCollector",
                Required,
            ),
            ("serializerName", "string", Text("default")),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Debug\\TraceableEncoder",
        &[
            (
                "encoder",
                "Symfony\\Component\\Serializer\\Encoder\\EncoderInterface|Symfony\\Component\\Serializer\\Encoder\\DecoderInterface",
                Required,
            ),
            (
                "dataCollector",
                "Symfony\\Component\\Serializer\\DataCollector\\SerializerDataCollector",
                Required,
            ),
            ("serializerName", "string", Text("default")),
        ],
    ),
    (
        "Symfony\\Component\\Serializer\\Debug\\TraceableSerializer",
        &[
            (
                "serializer",
                "Symfony\\Component\\Serializer\\SerializerInterface&Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface&Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface&Symfony\\Component\\Serializer\\Encoder\\EncoderInterface&Symfony\\Component\\Serializer\\Encoder\\DecoderInterface",
                Required,
            ),
            (
                "dataCollector",
                "Symfony\\Component\\Serializer\\DataCollector\\SerializerDataCollector",
                Required,
            ),
            ("serializerName", "string", Text("default")),
        ],
    ),
];

/// `metadata` with the `__construct()` of its class, unless it declares one.
pub(super) fn with_constructor_parameters(metadata: ClassMetadata) -> ClassMetadata {
    if metadata.declared_method("__construct").is_some() {
        return metadata;
    }
    let Some((_, parameters)) = PARAMETERS.iter().find(|(class, _)| *class == metadata.name) else {
        return metadata;
    };
    let parameters = parameters
        .iter()
        .map(|(name, ty, default)| {
            let parameter = ParameterMetadata::new(name, Some(ty));
            match default {
                Required => parameter,
                Null => parameter.with_default(Value::Null),
                EmptyArray => parameter.with_default(Value::Array(PhpArray::new())),
                Bool(value) => parameter.with_default(Value::Bool(*value)),
                Text(value) => parameter.with_default(Value::from(*value)),
            }
        })
        .collect();
    metadata.with_method(MethodMetadata::public("__construct").with_parameters(parameters))
}
