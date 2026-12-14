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

After `new \DateTimeImmutable()` fails, `getLastErrors()` is read from
the exception, which names one error (its position and message).

Not ported yet: the data model, the stream writer and reader generators,
`JsonStreamWriter`, `JsonStreamReader`, the instantiators, the property
metadata loaders, the attributes, `StreamerDumper`, the cache warmer and
the compiler passes.
