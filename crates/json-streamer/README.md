<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony JsonStreamer

Private workspace crate: a port of `symfony/json-streamer` v8.2.3
(`85f4c1c6`). MIT; Symfony source and tests copyright Fabien Potencier. No
PHP source code is used. Unofficial, not affiliated with or endorsed by
Symfony or PHP.

```rust
use php2rs_rustfony_json_streamer::read::splitter;
use php2rs_rustfony_json_streamer::stream::Stream;

let stream = Stream::from_bytes(*b"[100,200]");
let items: Vec<(usize, usize)> = splitter::split_list(&stream, 0, None, None)
    .unwrap()
    .unwrap()
    .map(|item| item.map(|(_, boundary)| (boundary.offset, boundary.length)))
    .collect::<Result<_, _>>()
    .unwrap();
assert_eq!(vec![(1, 3), (5, 3)], items);
```

A PHP stream resource is a [`Stream`](src/stream.rs): an in-memory
`php://temp` stream, which can seek, or a stream that reads forward only
(one end of `stream_socket_pair()`). Its clones share the stream and its
position. The splitter reads lazily, as upstream's generators do: the
items before an error come first.

| Contract | Source | Evidence |
|---|---|---|
| `Splitter`: the boundaries of the items of a list or a dict, read in chunks, with a description of the nested collections, so that an item is not scanned again at each level; `isList()`, `hasListKeys()`, `null`, `JSON is not valid.` | `Read/Splitter.php` | SplitterTest (2 `n/a`) |
| `Decoder`: `decodeString()`, `decodeStream()`, `validateStream()`, `hasDuplicateKeys()`, `isNull()` | `Read/Decoder.php` | DecoderTest (1 `n/a`) |
| `DateTimeValueObjectTransformer`, `DateIntervalValueObjectTransformer`, `DateTimeZoneValueObjectTransformer`, `BcMathNumberValueObjectTransformer`, `GmpNumberValueObjectTransformer`, `UuidValueObjectTransformer`, `UlidValueObjectTransformer` (option `uid_format`), the deprecated `DateTimeToStringValueTransformer` and `StringToDateTimeValueTransformer` (their deprecation is triggered when the first one is made), `PropertyValueTransformerInterface`, `ValueObjectTransformerInterface` | `Transformer/*.php`, `ValueTransformer/*.php` | DateTimeValueObjectTransformerTest, DateIntervalValueObjectTransformerTest, DateTimeZoneValueObjectTransformerTest, BcMathNumberValueObjectTransformerTest, GmpNumberValueObjectTransformerTest, UuidValueObjectTransformerTest, UlidValueObjectTransformerTest, DateTimeToStringValueTransformerTest, StringToDateTimeValueTransformerTest |
| The exceptions as one error with a class (and PHP's own exceptions going through) | `Exception/*.php` | the tests above |
| The data model: write and read nodes (`ScalarNode`, `BackedEnumNode`, `ObjectNode` with mocks, `CollectionNode`, `CompositeNode` and its sorting and checks) | `DataModel/**/*.php` | CompositeNodeTest (Read and Write), ObjectNodeTest |
| `#[StreamedName]` and `#[ValueTransformer]` (a service id or a callable, `LogicException` without either) | `Attribute/*.php` | ValueTransformerTest |
| `PropertyMetadataLoader` (public non-static properties, types from type-info's resolver), `GenericTypePropertyMetadataLoader` (`@template` values replaced, as type-info gives them), the Read and Write `AttributePropertyMetadataLoader` (streamed names, value transformer services and callables, their messages), the deprecated `DateTimeTypePropertyMetadataLoader`s | `Mapping/**/*.php` | PropertyMetadataLoaderTest, GenericTypePropertyMetadataLoaderTest, Read and Write AttributePropertyMetadataLoaderTest |
| `StreamWriterGenerator`: the data model of a type (generic depth checks, mocks for repeated classes, virtual properties without a get hook skipped, transformer accessors) and the generated PHP file, byte-equal to upstream's fixtures; the file name is `hash('xxh128', $type.StreamerDumper::FORMAT_VERSION)`, the `cache_variant` option and `.json.php` | `Write/StreamWriterGenerator.php`, `Write/PhpGenerator.php`, `StreamerDumper.php` | StreamWriterGeneratorTest  |
| `StreamReaderGenerator`: the data model of a type (virtual properties without a set hook skipped, transformer accessors) and the generated PHP files (from a string and from a stream), byte-equal to upstream's fixtures | `Read/StreamReaderGenerator.php`, `Read/PhpGenerator.php` | StreamReaderGeneratorTest (the file upstream only `require`s is compared with the one PHP generated and required, `scripts/record.sh json-streamer-generated`) |
| `JsonStreamReader`: `create()` with the date, number and uid transformers by default, `read()` of a string or a stream. It does not run the generated PHP file: it runs the same data model with the same providers, guards and messages (value transformers applied in the accessor's order; properties written as a `declare(strict_types=1)` file writes them, a `TypeError` as `UnexpectedValueException`); an object read from a stream is a lazy ghost, read when first used; the items of a collection are read at once when they can be, and a dict key that comes twice is refused; a collection that is not `array` is a `Generator` read at once | `JsonStreamReader.php`, `Read/PhpGenerator.php` | JsonStreamReaderTest, JsonStreamWriterTest::testWrittenEmptyDictionaryCanBeReadFromStream |
| `JsonStreamWriter`: `create()` with the date, number and uid transformers by default, `write()` gives the JSON chunks. It does not run the generated PHP file: it runs the same data model branch by branch, with the same chunks (of 8,192 bytes or more) as the PHP generator's `yield`s (the write accessor expressions are parsed and evaluated); `json_encode()` errors as `NotEncodableValueException`, the maximum depth of 512 | `JsonStreamWriter.php`, `Write/PhpGenerator.php` | JsonStreamWriterTest |
| `LazyInstantiator` (lazy ghosts of the declared classes; `stdClass` and `DateTimeImmutable` made at once) | `Read/LazyInstantiator.php` | LazyInstantiatorTest |
| `StreamerDumper` with a config cache (feature `config`: the file written through `ConfigCacheFactoryInterface::cache()`, not again when it is fresh; with a `ReflectionClassResource` for each class the type needs) and without one | `StreamerDumper.php` | StreamerDumperTest (5 of 5) |
| `StreamerCacheWarmer`: the writer and reader files of the streamable classes, errors logged at `debug` | `CacheWarmer/StreamerCacheWarmer.php` | StreamerCacheWarmerTest |
| `#[JsonStreamable]` (its `asObject` and `asList`), `StreamablePass`, `TransformerPass`, `CheckTypeInfoPass`, `DeprecateValueTransformerTagPass` and the run-time constructors of the services FrameworkBundle's `json_streamer.php` defines (feature `dependency-injection`; `getValueObjectClassName()` is what the class metadata says the static method returns) | `Attribute/JsonStreamable.php`, `DependencyInjection/*.php` | StreamablePassTest, TransformerPassTest, CheckTypeInfoPassTest, DeprecateValueTransformerTagPassTest, FrameworkBundle's JsonStreamerTest |
| `JsonStreamerBundle` and its `Resources/config/json_streamer.php` (feature `dependency-injection`) | `JsonStreamerBundle.php` | JsonStreamerBundleTest; the tests boot a kernel (`php2rs-rustfony-bundle-test`) |

After `new \DateTimeImmutable()` fails, `getLastErrors()` is read from
the exception, which names one error (its position and message).

The test fixture classes are recorded from PHP
(`scripts/record.sh json-streamer-fixtures`) and declared on the shared
PHP class runtime `php2rs-class-runtime`; the generated PHP files are text
and are not run. Callables are `Closure` values (`php::Closure`).

Not ported yet: `JsonStreamerBundle` and its `Resources/config`.
