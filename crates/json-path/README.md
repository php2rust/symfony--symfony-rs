<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-json-path

Port of [symfony/json-path](https://github.com/symfony/json-path) v8.2.2
(`d75bd12f`): crawl a JSON document with an RFC 9535 JSONPath query.

| PHP | Rust |
| --- | --- |
| `JsonCrawler` | `JsonCrawler` (`find()` through `JsonCrawlerInterface`) |
| `resource\|string $raw` | `Raw`: a JSON string, or a json-streamer `Stream` |
| `JsonPath` | `JsonPath` (`key()`, `index()`, `deepScan()`, `all()`, `first()`, `last()`, `slice()`, `filter()`) |
| `JsonPathCrawler`, `JsonPathCrawlerInterface` | the same |
| `$functionsProvider` (a PSR-11 container of callables) | `FunctionsProvider`, `FunctionsLocator`; a function is `Fn(&[Value]) -> Result<Value, String>`, an `Err` is the `\Exception` it threw |
| `$functionsMetadata` | `HashMap<String, FunctionMetadata>` (`arity`, `return_type`) |
| `Nothing::Nothing` | `Nothing::value()`, the PHP object a custom function receives |
| `Tokenizer\*`, `JsonPathUtils` | `tokenizer`, `json_path_utils` |
| `Attribute\AsJsonPathFunction` | `attribute::AsJsonPathFunction` |
| `Test\JsonPathAssertionsTrait` and its constraints | `test` module: the `assert_json_path_*()` functions return `Err(AssertionFailedError)` with PHPUnit's message |
| the exceptions | `Error` with its `Class` and PHP's messages |
| `JsonPathBundle`, `JsonPathPass` and `Resources/config/json_path.php` (feature `dependency-injection`): the tagged functions and their arity and return type | JsonPathBundleTest, JsonPathPassTest; the tests boot a kernel (`php2rs-rustfony-bundle-test`) |

- Nodes are PHP values (`php2rs_compatibility_tools::value::Value`): the document is decoded as
  `json_decode($json, false)` does, and the nodes `find()` returns have
  their objects converted to arrays, as upstream returns them.
- The node budget and the regular expression work budget are upstream's.
  The regular expressions of `match()` and `search()` run on php-pcre,
  whose engine runs patterns without lookaround or backreferences in linear
  time: such a pattern never reaches a backtracking limit, so upstream's
  three tests of pathological patterns (`(a+)+[^a!]`, `(a?){11}[^a]`) are n/a.
- A query is a `str`: a query holding bytes that are not UTF-8 cannot be
  written (one dataset of `testUtf8InvalidPropertyName` is not replayed).

## Tests

`JsonCrawlerTest`, `CustomFunctionTest` and `JsonPathTokenizerTest` replay
what PHP 8.4 did when running them on the pinned sources
(`tests/data/crawls.json`, recorded by
`oracle/recorders/json_path_crawler.php`): each crawler gets the same input,
and each `find()` or `tokenize()` must return what PHP returned, or fail
with the same exception and message. The tests that bound time or bytes read
check those bounds too; the memory bounds are not checked. The compliance
test suite (`cts.json`) is fetched by `scripts/fetch-upstream.sh`.
