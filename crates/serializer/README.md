<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Serializer

Private workspace crate: a port of `symfony/serializer` v8.2.2
(`286dc817`). MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

This first part holds what the Symfony UX live components use: the
`Serializer`, `ObjectNormalizer`, `ArrayDenormalizer`, the JSON encoder,
the class metadata with its `AttributeLoader`, and the name converters.

```rust
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_serializer::encoder::JsonEncoder;
use php2rs_rustfony_serializer::serializer::Serializer;
use php2rs_rustfony_serializer::{Component, SerializerInterface};

let serializer = Serializer::new(
    Vec::new(),
    vec![Arc::new(JsonEncoder::default()) as Component],
    PhpArray::new(),
)?;
let json = serializer.serialize(&Value::from("a"), "json", &PhpArray::new())?;
assert_eq!(json.to_string_lossy(), "\"a\"");
# Ok::<(), php2rs_rustfony_serializer::Error>(())
```

| Contract | Source | Evidence |
|---|---|---|
| The attributes (`Context`, `DiscriminatorMap`, `Groups`, `MaxDepth`, `SerializedName`, `SerializedPath`, `Ignore`) with upstream's argument checks and messages | `Attribute/*.php` | ContextTest, DiscriminatorMapTest, GroupsTest, MaxDepthTest, SerializedNameTest, SerializedPathTest |
| The name converters: camel case to snake case and back, with `require_snake_case_properties` | `NameConverter/*.php` | CamelCaseToSnakeCaseNameConverterTest, SnakeCaseToCamelCaseNameConverterTest |
| `JsonEncode`, `JsonDecode`, `JsonEncoder`, `ChainEncoder`, `ChainDecoder` (encoders cached per format unless context aware) | `Encoder/*.php` | JsonEncodeTest, JsonDecodeTest, JsonEncoderTest, ChainEncoderTest, ChainDecoderTest |
| `ArrayDenormalizer`: `Foo[]` through the nested denormalizer, key types, `object_to_populate` per item | `Normalizer/ArrayDenormalizer.php` | ArrayDenormalizerTest |
| `DateTimeNormalizer` (formats, time zones, `datetime_cast`, the loose constructor's deprecation) and `DateTimeZoneNormalizer`, over php-date's `DateTimeImmutable` and `\DateTime` objects | `Normalizer/DateTime*Normalizer.php` | DateTimeNormalizerTest, DateTimeZoneNormalizerTest |
| `BackedEnumNormalizer` (`allow_invalid_values`; enums declared with `php::register_enum`), `JsonSerializableNormalizer` (circular references) and `UnwrappingDenormalizer` (`unwrap_path`) | `Normalizer/BackedEnumNormalizer.php`, `Normalizer/JsonSerializableNormalizer.php`, `Normalizer/UnwrappingDenormalizer.php` | BackedEnumNormalizerTest, JsonSerializableNormalizerTest, UnwrappingDenormalizerTest |
| `ProblemNormalizer`: a `FlattenException` as an RFC 7807 problem, with the violations of a `PartialDenormalizationException` in an HTTP exception (`ErrorObject`) | `Normalizer/ProblemNormalizer.php` | ProblemNormalizerTest |
| `TranslatableNormalizer`: a translatable object's `trans($translator, $locale)` | `Normalizer/TranslatableNormalizer.php` | TranslatableNormalizerTest |
| `CsvEncoder`: dotted headers for nested arrays, formulas escaping, BOM, the depth and size limits; `fgetcsv()`/`fputcsv()` in `php::csv` | `Encoder/CsvEncoder.php` | CsvEncoderTest; `tests/php/csv_test.rs` (recorded `fgetcsv()`/`fputcsv()`) |
| `XmlEncoder`: elements and `@` attributes, `#` text, `#comment`, CDATA wrapping, numeric keys as `item`, namespaces, `DOMNode` and `SimpleXMLElement` values; a `DOMDocument` model with libxml's `saveXML()` (`php::dom`, from probes of PHP 8.4.27 on libxml 2.9.14) and php-dom's `loadXML()` for decoding | `Encoder/XmlEncoder.php` | XmlEncoderTest |
| `ConstraintViolationListNormalizer`: a validator violation list (any object that is a `ConstraintViolationListInterface`; its violations through their getters) as an RFC 7807 problem, with the name converter on each segment of a property path | `Normalizer/ConstraintViolationListNormalizer.php` | ConstraintViolationListNormalizerTest |
| `DateIntervalNormalizer` (php-value's `DateInterval`, `dateinterval_format`) and `NumberNormalizer` (php-value's `BcMath\Number`, and `\GMP` objects of `php::gmp` on num-bigint) | `Normalizer/DateIntervalNormalizer.php`, `Normalizer/NumberNormalizer.php` | DateIntervalNormalizerTest, NumberNormalizerTest |
| `CustomNormalizer`: an object's own `normalize()`/`denormalize()`, called with the serializer as a `ComponentObject` | `Normalizer/CustomNormalizer.php` | CustomNormalizerTest |
| `FormErrorNormalizer` (a form's errors and its children's, through the form's methods), `PropertyNormalizer` (properties through reflection, `normalize_visibility`; readonly and typed properties) and `UidNormalizer` and `MimeMessageNormalizer` (on the PHP objects of the Mime classes below) | `Normalizer/FormErrorNormalizer.php`, `Normalizer/PropertyNormalizer.php`, `Normalizer/UidNormalizer.php`, `Normalizer/MimeMessageNormalizer.php` | FormErrorNormalizerTest, PropertyNormalizerTest (7 tests on `PropertyDummy`), UidNormalizerTest, MimeMessageNormalizerTest |
| `DebugCommand` (feature `console`): `debug:serializer`, a class's attribute metadata dumped with the console `Dumper` (var-dumper) in a table | `Command/DebugCommand.php` | DebugCommandTest |
| symfony/mime values as PHP objects (feature `mime`): `RawMessage`, `Message`, `Email`, `TextPart`, `DataPart`, `AlternativePart`, `MixedPart`, `Headers`, the seven header classes and `Address` declared with PHP's private properties; `*_to_value()` and `*_from_value()` convert the `php2rs-rustfony-mime` crate's values, and the constructors and setters the normalizers call run on that crate. Another crate's subclass of `Email` is declared with `register_email_subclass()` (its private properties and how to read and write them; twig-bridge's `TemplatedEmail`). Not held: the other multipart parts (related, digest, form data), message and S/MIME parts, a `DraftEmail`, stream or file bodies, generator messages | none | MimeMessageNormalizerTest (+ JSON recorded from PHP, `tests/data/mime.json`), SerializerPassTest (`testNamedSerializerMimeMessageNormalizersDoNotShareState`); symfony/mime's EmailTest and MessageTest `testSymfonySerialize` (`tests/mime_component/`); twig-bridge's TemplatedEmailTest `testSymfonySerialize` |
| symfony/uid objects as PHP values (feature `uid`): `UidObject` over the `php2rs-rustfony-uid` crate's `Uuid` and `Ulid`, the component's classes in the class table with their `fromString()`, and applications' subclasses | none | UidNormalizerTest, SerializerTest (uid denormalization errors) |
| `DataUriNormalizer` (duck-typed: PHP's `\SplFileInfo`/`\SplFileObject` and http-foundation's `File` through their methods, created with the classes a port registers; the MIME type guesser is any object with `guessMimeType()`, no `MimeTypes::getDefault()` without one) | `Normalizer/DataUriNormalizer.php` | DataUriNormalizerTest (26) |
| `YamlEncoder` (feature `yaml`): the YAML component's dumper and parser, `yaml_indentation`, `preserve_empty_objects` | `Encoder/YamlEncoder.php` | YamlEncoderTest |
| `GetSetMethodNormalizer`: getters (`get`, `is`, `has`, `can`) and setters through the class table, the constructor for objects without setters, `#[Ignore]` and the legacy `Annotation\Ignore` name, the shared setter cache | `Normalizer/GetSetMethodNormalizer.php` | GetSetMethodNormalizerTest; the discriminator provider tests of AbstractObjectNormalizerTest |
| `XmlFileLoader` (feature `xml-mapping`): XML mapping files checked against the serializer mapping XSD with php-dom's schema validation | `Mapping/Loader/XmlFileLoader.php` | XmlFileLoaderTest |
| `AttributeMetadata`, `ClassMetadata`, `ClassDiscriminatorMapping` | `Mapping/*.php` | AttributeMetadataTest, ClassMetadataTest |
| `SerializerPass` (feature `dependency-injection`): normalizers and encoders by tag and priority, named serializers and their child definitions, default context bindings, debug wrappers | `DependencyInjection/SerializerPass.php` | SerializerPassTest (35; the tests that compile a container check the compiled builder, not a container dumped with `PhpDumper`) |
| `NamedSerializerNestedNormalizersPass` and `AttributeMetadataPass` (feature `dependency-injection`): each named serializer's own copies of nested normalizers; the classes with serializer attributes on non-public members, for the attribute loader | `DependencyInjection/NamedSerializerNestedNormalizersPass.php`, `DependencyInjection/AttributeMetadataPass.php` | SerializerPassTest (named serializer tests), AttributeMetadataPassTest |
| The service constructors (feature `dependency-injection`) of `Serializer`, `ObjectNormalizer`, `ArrayDenormalizer`, `BackedEnumNormalizer`, `DateTimeNormalizer`, `DateTimeZoneNormalizer`, `JsonSerializableNormalizer`, `ProblemNormalizer`, `TranslatableNormalizer`, `UnwrappingDenormalizer`, `CustomNormalizer`, `NumberNormalizer`, `DateIntervalNormalizer`, `ConstraintViolationListNormalizer`, `FormErrorNormalizer`, `PropertyNormalizer`, `UidNormalizer`, `MimeMessageNormalizer`, `DataUriNormalizer`, `JsonEncoder`, `CsvEncoder`, `XmlEncoder`, `YamlEncoder`, `ClassMetadataFactory`, `LoaderChain`, `AttributeLoader`, `ClassDiscriminatorFromClassMetadata`, the name converters and (feature `data-collector`) `SerializerDataCollector` (a profiler collector service, `ProfiledSerializerDataCollector`, that the traceable services share; its class is registered for `unserialize()` of a stored profile), `TraceableNormalizer`, `TraceableEncoder` and `TraceableSerializer`, for `FrameworkBundle`'s `serializer.php`; a lazy service as a component (`dependency_injection::component_of`: a `LazyComponent` answers the proxy's interfaces and creates the real service on the first call that needs it); a component's `default_context()` (the `defaultContext` property reflection reads) and, on a `ComponentObject`, the `setSerializer()`, `setNormalizer()` and `setDenormalizer()` method calls a container adds (the argument held weakly) | none | `tests/dependency_injection/service_objects.rs`; SerializerPassTest (named serializer tests, debug, decorated and lazy normalizers) |
| The serializer as http-kernel's `PayloadSerializer` and `ResultSerializer` (feature `http-kernel`: `PayloadSerializerAdapter`, `payload_error()` sorting the exceptions as `RequestPayloadValueResolver`'s `catch` blocks do; `ResultSerializerAdapter`, `serialize_error()` for `SerializeControllerResultAttributeListener`) | none (glue for http-kernel's `RequestPayloadValueResolver.php` and `SerializeControllerResultAttributeListener.php`) | symfony-http-kernel's RequestPayloadValueResolverTest, UploadedFileValueResolverTest and SerializeControllerResultListenerTest |
| `Serializer`, `AbstractNormalizer`, `AbstractObjectNormalizer`, `ObjectNormalizer`, the class metadata factory and `AttributeLoader` | `Serializer.php`, `Normalizer/*.php`, `Mapping/**/*.php` | used by the tests above; their own tests follow with recorded fixture classes |
| Deeply nested data: `deserialize()` follows a document as deep as the decoder reads it (511 objects in JSON, 256 in XML), `serialize()` writes the objects back, and `CsvEncoder` writes arrays that the program made (1,000 levels recorded), on a thread's 2 MiB stack; the XML documents also on 1 MiB (the main thread on Windows). `Serializer` (`normalize()`, `denormalize()`), `XmlEncoder` (`buildXml()`, `parseXml()`) and `CsvEncoder` (`flatten()`) continue on stack from the heap when the thread's stack is nearly full (`php2rs-call-stack`), as PHP's call stack grows on the heap | `Serializer.php`, `Encoder/XmlEncoder.php`, `Encoder/CsvEncoder.php` | `tests/depth_test.rs`: 20 cases recorded from PHP 8.4.27 (`oracle/recorders/serializer_depth.php`, `scripts/record.sh serializer-depth`), on each side of the limits of `json_decode()` and libxml |
| Options of 8.2: `SKIP_INVALID_ATTRIBUTES`, `IGNORED_GROUPS`, `ENABLE_DEFAULT_GROUPS`, `XmlEncoder`'s `force_collection` and `BOOLEAN_REPR`, an associative `CsvEncoder::HEADERS_KEY` | `Normalizer/AbstractNormalizer.php`, `Normalizer/AbstractObjectNormalizer.php`, `Encoder/*.php` | SkipInvalidAttributesTest, GroupsTestTrait, AttributesTestTrait, XmlEncoderTest, CsvEncoderTest |
| Generic template types (`T` in `Box<Circle>`), arrays of union types, and the collection class a property declares | `Normalizer/AbstractObjectNormalizer.php` | AbstractObjectNormalizerTest, DenormalizeArrayOfUnionTypesTest |
| Names and paths per group; `DiscriminatorMapType`, `LoaderChainAwareInterface` and the types that several discriminator values share | `Attribute/*.php`, `Mapping/**/*.php` | the mapping tests, MetadataAwareNameConverterTest, SerializerTest |
| `Serializer::shutdown()` and the shared cache keys of `Serializer` and `MetadataAwareNameConverter` | `Serializer.php`, `NameConverter/MetadataAwareNameConverter.php` | SerializerTest, MetadataAwareNameConverterTest |
| `SerializerBundle` with its `Resources/config/*.php` (feature `dependency-injection`, module `bundle`): the normalizers and encoders, the mapping files, named serializers, the cache pool; `SerializerCacheWarmer`, which writes the class metadata to a PHP file | `SerializerBundle.php`, `CacheWarmer/SerializerCacheWarmer.php` | SerializerBundleTest, SerializerCacheWarmerTest (one test n/a: Rust has no autoloader) |
| Feature `dependency-injection`: an application's own normalizers, encoders and name converters in the services, and the methods of a serializer and of its components called by name, a `JsonEncoder` with its own `JsonEncode` and `JsonDecode` | `Normalizer/*Interface.php`, `Encoder/*Interface.php`, `NameConverter/NameConverterInterface.php` | 16 recorded calls (`scripts/record.sh serializer-objects`) |
| Feature `dependency-injection`: `AttributeMetadata`, `ClassMetadata` and `ClassDiscriminatorMapping` as PHP objects, and an application's own mapping loader, metadata factory and discriminator resolver in the services | `Mapping/*.php`, `Mapping/Loader/LoaderInterface.php`, `Mapping/Factory/ClassMetadataFactoryInterface.php` | 121 recorded calls and 8 serialized texts (`scripts/record.sh serializer-mapping-objects`) |
| The exceptions as PHP objects (`ErrorObject`): PHP code makes them with `new`, reads their path, types and attributes, and adds its own to the collected errors | `Exception/*.php`, `Serializer.php` | 23 recorded exceptions and 9 denormalizations (`scripts/record.sh serializer-exception-objects`) |

How the Rust form differs from PHP's:

- A normalizer, encoder or serializer is a `SerializerComponent`; its
  `as_*` methods answer `instanceof` for the component's interfaces.
- A `Serializer` gives itself to its normalizers as a weak link (PHP
  collects the cycle; Rust does not).
- `ObjectNormalizer` keeps its readable/writable attribute caches per
  instance (PHP keeps some of them static).
- `json_decode_detailed_errors` needs the feature that takes seld/jsonlint
  (upstream: an installed package); without it, upstream's
  `UnsupportedException`.
- `DateTimeNormalizer` creates `DateTimeImmutable`, `DateTime` and the
  subclasses of them that the class table declares
  (`php::date_child::DateChild`: the php-date object under the
  subclass's name); another class gives a `LogicException`.
- PHP finds an enum's cases from its class name; Rust needs them
  registered: `php::register_enum` declares the enum in the class table
  and keeps its case objects for `BackedEnumNormalizer`.
- `ProblemNormalizer` reads the classes of other components as PHP
  objects (`FlattenException` getters, `HttpExceptionInterface`,
  `getPrevious()`, `getViolations()`, a translator's `trans()`), so the
  serializer needs no error-handler or kernel dependency.
- `YamlEncoder`'s parser creates `stdClass` objects for `!php/object`
  (PHP creates any declared class).
- `XmlEncoder` saves only without an encoding or in UTF-8 (libxml
  converts other encodings through iconv: refused), and loads only with
  `LIBXML_NONET`, `LIBXML_NOBLANKS` and `LIBXML_COMPACT` (other load
  options are refused). Decoding parses the data twice: php-dom's
  `loadXML()` for libxml's errors, its `Dom\XMLDocument` for the tree.
- A document in an encoding that libxml gives to iconv is decoded with
  `encoding_rs` (its names are WHATWG labels, plus UTF-7); an encoding
  that iconv knows and `encoding_rs` does not is refused.
- `Serializer` gets more stack (`stacker`) for deeply nested data, as
  PHP keeps its call frames on the heap.
- The Mime classes are PHP objects (`mime::MimeObject`) whose state
  is PHP's private properties; Rust code gives the serializer a
  `php2rs-rustfony-mime` value through `mime::message_to_value()` (and the other
  `*_to_value()` functions) and gets one back with
  `mime::message_from_value()`. An `Email`'s generated body
  (`cachedBody`) is written out but not read back: the Rust e-mail makes
  it again. The `ObjectNormalizer` gives `[]` for a php-date object
  (PHP reads its getters), so a `DateHeader`'s date needs a
  `DateTimeNormalizer`, as a FrameworkBundle serializer has.
- A lazy normalizer service (a container proxy) does not create the real
  normalizer when a serializer takes it: PHP's proxy is created at the
  first method call (`setSerializer()` in the serializer's constructor),
  but a container builder creates one service at a time. The
  `LazyComponent` keeps the `set*()` calls and makes them on the real
  normalizer when it creates it, at the first normalize call.
