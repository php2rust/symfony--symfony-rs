<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony Yaml

Private workspace crate: a port of `symfony/yaml` v8.2.2 (`0125834b`), as
installed by symfony/demo. MIT; Symfony source and tests copyright Fabien
Potencier. Unofficial, not affiliated with or endorsed by Symfony.
Values are `php-value` values (PLAN.md decision 3).

| Contract | Source | Evidence |
|---|---|---|
| `Yaml::PARSE_*` / `DUMP_*` flag values; `parse()`, `parseFile()`, `dump()` | `Yaml.php` | YamlTest (5 of 5), replayed |
| `ParseException` message: final dot moved after ` in "<file>"` (json_encode, unescaped slashes and Unicode), ` at line N` (N ≥ 0), ` (near "<snippet>")` (truthy snippet) | `Exception/ParseException.php` | ParseExceptionTest (3); unit tests |
| JSON Schema of a document: the `# yaml-language-server: $schema=` and `# $schema:` headers (relative paths, `file:` URIs, fragments, `none`), and the validation with the line of each violation | `Schema/*.php` | FileHeaderSchemaResolverTest (11), SchemaValidatorTest (24) |
| Double-quoted escapes (`\0 \a \b \t \n \v \f \r \e \  \" \/ \\ \N \_ \L \P \xHH \uHHHH \UHHHHHHHH`), PCRE alternative order (`\xZZ` is `\x` + `ZZ`), `utf8chr()` bytes, `Found unknown escape character "%s".`; single-quoted `''` | `Unescaper.php` | 333 recorded cases |
| When strings need double or single quoting (keywords, `\s`/`\p{Zs}` under `/u`), and how they are escaped (`str_replace` order) | `Escaper.php` | 347 recorded cases |
| `TaggedValue` | `Tag/TaggedValue.php` | InlineTest tag tests |
| Inline YAML: flow sequences and mappings, quoted and plain scalars, ints/floats/octal/hex/`.inf`/`.nan`, booleans and null, anchors and aliases, merge keys, `!!str` `!!null` `!!bool` `!!int` `!!float` `!!binary`, custom tags, `!php/const` `!php/enum` `!php/object` (a `ParseException` thrown while `unserialize()` runs ends the parse; `ParseException::into_thrown()`/`from_thrown()`), `PARSE_OBJECT_FOR_MAP`, nesting and alias limits (with a bound on the nodes that collection aliases expand to), anchors, aliases, tags and constants as flow mapping keys, single pair mappings in flow sequences, and `dump()` with the `DUMP_*` flags | `Inline.php`, `ParserState.php` | InlineTest (108 of 109; 1 `n/a`), on upstream's provider data |
| Block YAML: mappings and sequences (compact and unindented), block scalars with chomping and indentation indicators, plain and quoted multi-line scalars, multi-line flow collections, anchors and aliases (circular references), merge keys, tags on blocks, `%YAML` headers, document markers and the root node's properties, line numbers and snippets in errors, `parseFile()`; a byte order mark at the start of a stream is dropped | `Parser.php` | ParserTest (218 of 218): recorded calls replayed; unreadable-file case exercised live on Unix against the unprivileged oracle |
| Block YAML out: mappings and sequences up to the inline level, `DUMP_MULTI_LINE_LITERAL_BLOCK` (indentation and chomping indicators), tagged values, `DUMP_OBJECT_AS_MAP`, `DUMP_COMPACT_NESTED_MAPPING`, `DUMP_NUMERIC_KEY_AS_STRING`, `DUMP_NULL_AS_EMPTY`, floats without loss of precision, the indentation | `Dumper.php` | DumperTest (69 of 69), replayed |
| The YAML test suite cases upstream runs (250 of the 402 in yaml-test-suite 2022.01.17; upstream skips the rest) | `Parser.php` | YamlTestSuiteTest, replayed |
| Timestamps: what PHP's date parser accepts among strings matching the timestamp regex, rollover of out-of-range fields, int/float timestamps and `PARSE_DATETIME` objects | `Inline.php` + PHP behaviour | 1,221 recorded inputs |

Vectors: `scripts/record.sh yaml` runs `oracle/recorders/yaml_*.php` with
the pinned Symfony Yaml and writes `tests/data/`, including the upstream
tests' data-provider rows (`yaml_test_providers.php`) and, for ParserTest,
DumperTest, YamlTest and YamlTestSuiteTest, every call each upstream test
makes to the parser and the dumper with what PHP returned or threw
(`yaml_test_calls.php`: it runs the upstream test methods on the oracle
with recording subclasses of the real Parser and Dumper, and fails unless
every upstream test passes there). The Rust tests replay those calls under
the upstream test names and check the exception each test expects
(`tests/common/replay.rs`).
The permission-dependent ParserTest uses `tests/data/unreadable_file.json`
instead of the skipped root recording: `scripts/record.sh yaml-unreadable`
runs the pinned oracle as UID 1000, copies the upstream fixture into its
private temporary directory, applies mode 0200, and records the exception
plus readable/restored controls. The Rust case builds the same preconditions
in a private temporary directory on Unix. It requires an unprivileged
process; `scripts/linux-test.sh` enforces this. Windows omits this Unix
permission test, matching upstream's platform restriction.

`tests/Fixtures/` is upstream's Tests/Fixtures (MIT), without the PHP
enums. `tests/yaml-test-suite/` has the `in.yaml` of each case
YamlTestSuiteTest runs, from [yaml-test-suite](https://github.com/yaml/yaml-test-suite)
at `6ad3d2c6` (MIT, Ingy döt Net; `License` there); `scripts/fetch-upstream.sh`
fetches the whole suite where upstream's test looks for it.

## Rust shape

- PHP's static `Inline` state is an `Inline` value. Constants, enums and
  the classes `unserialize()` may create come from an `Environment`
  (PHP's global state); `Environment::new()` has PHP's core constants and
  the `Yaml::*` flags.
- Input and strings are bytes (`PhpString`), as in PHP. Where upstream
  applies a `/u` pattern, input that is not UTF-8 fails with PCRE's
  message.
- `!php/object` unserializes only allowed classes, with PHP's
  `allowed_classes` semantics (PLAN.md decision 3).
- The nested parsers PHP creates for blocks share the anchors, the
  `ParserState` and Inline's static state with their parent; here one
  borrowed `Shared` holds them for every block of a parse.
- Upstream's patterns stay `regex` patterns where the crate matches the
  same; the ones whose possessive quantifiers or lookarounds change the
  match (the mapping-key line, document markers, `%YAML` header, root
  anchor) are matchers written to PCRE's semantics.

## Differences

- Where PHP throws a `TypeError` instead of a `ParseException` (a scalar
  merged under `<<: &anchor`, an object as a merge item), the port returns
  a `ParseException` with the `TypeError`'s message, without its
  "called in <file> on line N" suffix.
- The parser recurses, as upstream's does. A debug build needs more than
  2 MiB of stack for a document near 256 nesting levels (the default limit
  is 128); parse such a document on a thread with a larger stack
  (`std::thread::Builder::stack_size`).

## The lint:yaml command

`Command/LintCommand.php`, behind the `console` feature (symfony-console),
with LintCommandTest (60 of 60) and 302 runs recorded from PHP
(`tests/data/lint_command.json`: every format and verbosity,
`--parse-tags`, JSON Schemas, several files, `--exclude`, a directory,
errors). The
parser takes an `Environment`: the constants `!php/const` may name.

- The JSON Schema validation is behind the `json-schema` feature
  (`opis-json-schema`, the port of opis/json-schema). Without the feature
  the command says what upstream says when that package is not installed.
- The Console 8.2 parts that the command uses (`GitlabCiReporter`,
  `%command.invocation%`, path completion) are in the Console port.
- Upstream's error handler turns a deprecation raised while parsing into
  a ParseException; symfony/yaml 8 raises none, so there is no handler.
- A directory is listed in the order the system gives, as PHP's
  `RecursiveDirectoryIterator` does, so the order of files can differ
  between systems; `is_readable()` is whether the path opens for reading.
- A file name that is not UTF-8 is shown lossily (PLAN.md decision 11).
