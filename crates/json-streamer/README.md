# Symfony JsonStreamer

Private workspace crate: a port of `symfony/json-streamer` v8.1.12
(`20acdd40`). MIT; Symfony source and tests copyright Fabien Potencier. No
PHP source code is used. Unofficial, not affiliated with or endorsed by
Symfony or PHP.

```rust
use symfony_json_streamer::read::splitter;
use symfony_json_streamer::stream::Stream;

let stream = Stream::from_bytes(*b"[100,200]");
let items: Vec<(usize, usize)> = splitter::split_list(&stream, 0, None)
    .unwrap()
    .unwrap()
    .collect::<Result<_, _>>()
    .unwrap();
assert_eq!(vec![(1, 3), (5, 3)], items);
```

A PHP stream resource is a [`Stream`](src/stream.rs): an in-memory
`php://temp` stream, which can seek, or a stream that reads forward only
(one end of `stream_socket_pair()`). Its clones share the stream and its
position. The lexer and the splitter read lazily, as upstream's
generators do: the tokens before an error come first.

| Contract | Source | Evidence |
|---|---|---|
| `Lexer`: the tokens and their positions, read in chunks of 8,192 bytes from an offset and a length (the stream rewound when it can seek); the token checks and their messages (`Unexpected "%s" token.`, `Expected scalar value`, `Expected dict key`, `Got %s dict key twice.`, `Expected end`, `Unterminated JSON.`, the maximum depth of 512) | `Read/Lexer.php` | LexerTest (13 of 13; testRfc8259Compliance has upstream's data sets without nst/json-test-suite, which is not installed) |
| `Splitter`: the boundaries of a list's or a dict's items, `null`, `JSON is not valid.` | `Read/Splitter.php` | SplitterTest (6 of 7, 1 `n/a`) |
| `Decoder`: `decodeString()`, `decodeStream()`, `isNull()` | `Read/Decoder.php` | DecoderTest |
| `DateTimeValueObjectTransformer`, `DateIntervalValueObjectTransformer`, `DateTimeZoneValueObjectTransformer`, the deprecated `DateTimeToStringValueTransformer` and `StringToDateTimeValueTransformer` (their deprecation is triggered when the first one is made), `PropertyValueTransformerInterface`, `ValueObjectTransformerInterface` | `Transformer/*.php`, `ValueTransformer/*.php` | DateTimeValueObjectTransformerTest, DateIntervalValueObjectTransformerTest, DateTimeZoneValueObjectTransformerTest, DateTimeToStringValueTransformerTest, StringToDateTimeValueTransformerTest |
| The exceptions as one error with a class (and PHP's own exceptions going through) | `Exception/*.php` | the tests above |
| The data model: write and read nodes (`ScalarNode`, `BackedEnumNode`, `ObjectNode` with mocks, `CollectionNode`, `CompositeNode` and its sorting and checks) | `DataModel/**/*.php` | CompositeNodeTest (Read and Write), ObjectNodeTest |
| `#[StreamedName]` and `#[ValueTransformer]` (a service id or a callable, `LogicException` without either) | `Attribute/*.php` | ValueTransformerTest |
| `PropertyMetadataLoader` (public non-static properties, types from type-info's resolver), `GenericTypePropertyMetadataLoader` (`@template` values replaced, from the class and its parents' `@extends`), the Read and Write `AttributePropertyMetadataLoader` (streamed names, value transformer services and callables, their messages), the deprecated `DateTimeTypePropertyMetadataLoader`s | `Mapping/**/*.php` | PropertyMetadataLoaderTest, GenericTypePropertyMetadataLoaderTest, Read and Write AttributePropertyMetadataLoaderTest |
| `StreamWriterGenerator`: the data model of a type (generic depth checks, mocks for repeated classes, virtual properties without a get hook skipped, transformer accessors) and the generated PHP file, byte-equal to upstream's fixtures; the file name is `hash('xxh128', $type).'.json.php'` | `Write/StreamWriterGenerator.php`, `Write/PhpGenerator.php`, `StreamerDumper.php` | StreamWriterGeneratorTest (10 of 10, 37 fixtures) |
| `StreamReaderGenerator`: the data model of a type (virtual properties without a set hook skipped, transformer accessors) and the generated PHP files (from a string and from a stream), byte-equal to upstream's fixtures | `Read/StreamReaderGenerator.php`, `Read/PhpGenerator.php` | StreamReaderGeneratorTest (12 of 12, 25 fixtures; the file upstream only `require`s is compared with the one PHP generated and required, `scripts/record.sh json-streamer-generated`) |
| `JsonStreamReader`: `create()` with the date transformers by default, `read()` of a string or a stream. It does not run the generated PHP file: it runs the same data model with the same providers, guards and messages (value transformers applied in the accessor's order; properties written as a `declare(strict_types=1)` file writes them, a `TypeError` as `UnexpectedValueException`); an object read from a stream is a lazy ghost, read when first used; a collection that is not `array` is a `Generator` read at once | `JsonStreamReader.php`, `Read/PhpGenerator.php` | JsonStreamReaderTest (41 of 42, 1 `n/a`: it plants a PHP file for PHP to run), JsonStreamWriterTest::testWrittenEmptyDictionaryCanBeReadFromStream |
| `JsonStreamWriter`: `create()` with the date transformers by default, `write()` gives the JSON chunks. It does not run the generated PHP file: it runs the same data model branch by branch, with the same chunks as the PHP generator's `yield`s (the write accessor expressions are parsed and evaluated); `json_encode()` errors as `NotEncodableValueException`, the maximum depth of 512 | `JsonStreamWriter.php`, `Write/PhpGenerator.php` | JsonStreamWriterTest (43 of 44, 1 `n/a`: it plants a PHP file for PHP to run) |
| `Instantiator` (`new $class()` and public property writes, a `TypeError` as `UnexpectedValueException`) and `LazyInstantiator` (lazy ghosts of the declared classes; `stdClass` and `DateTimeImmutable` made at once) | `Read/Instantiator.php`, `Read/LazyInstantiator.php` | InstantiatorTest, LazyInstantiatorTest |
| `StreamerDumper` with a config cache (feature `config`: the file written through `ConfigCacheFactoryInterface::cache()`, not again when it is fresh; written with no resources, as symfony-config has no `ReflectionClassResource`) and without one | `StreamerDumper.php` | StreamerDumperTest (3 of 4; testGetCacheResources needs `ReflectionClassResource`) |
| `StreamerCacheWarmer`: the writer and reader files of the streamable classes, errors logged at `debug` | `CacheWarmer/StreamerCacheWarmer.php` | StreamerCacheWarmerTest |
| `#[JsonStreamable]` (its `asObject` and `asList`), `StreamablePass`, `TransformerPass` and the run-time constructors of the services FrameworkBundle's `json_streamer.php` defines (feature `dependency-injection`; `getValueObjectClassName()` is what the class metadata says the static method returns) | `Attribute/JsonStreamable.php`, `DependencyInjection/*.php` | StreamablePassTest, TransformerPassTest, FrameworkBundle's JsonStreamerTest |

After `new \DateTimeImmutable()` fails, `getLastErrors()` is read from
the exception, which names one error (its position and message).

The test fixture classes are recorded from PHP
(`scripts/record.sh json-streamer-fixtures`) and declared on the shared
PHP class runtime `symfony-php-classes`; the generated PHP files are text
and are not run. Callables are `Closure` values (`php::Closure`).

Not ported yet: `StreamerDumper::getCacheResources()`'s
`ReflectionClassResource`s (symfony-config does not have that class).
