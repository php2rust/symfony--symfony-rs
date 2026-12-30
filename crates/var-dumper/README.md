<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony VarDumper

A port of the cloner and the CLI dumper of
`symfony/var-dumper` (the commit pinned in
`parity/symfony/var-dumper.tsv`): `VarCloner`, the `Data` it makes, the
`Stub` model, `Caster`, the stub casters, `CliDumper`, `HtmlDumper` and
`VarDumperTestTrait`. It is
what `DataCollector::cloneVar()` in symfony-http-kernel uses. MIT;
Symfony source and tests copyright Fabien Potencier. Unofficial, not
affiliated with or endorsed by Symfony or PHP.

```rust
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_var_dumper::VarCloner;

let mut value = PhpArray::new();
value.insert("count", Value::Int(1));
let data = VarCloner::default().clone_var_filtered(&Value::Array(value), 0);
assert!(data.get(&Key::from("count")).identical(&Value::Int(1)));
assert_eq!(data.to_php_string().as_bytes(), b"array (count=1)");
```

| Contract | Source | Evidence |
|---|---|---|
| `VarCloner::cloneVar()`: the breadth-first queue of items and stubs, `setMaxItems()`, `setMaxString()`, `setMinDepth()`, casters by class, parent, interface and `*` (an exception from a caster becomes a `ThrowingCasterException` entry) | `Cloner/VarCloner.php`, `Cloner/AbstractCloner.php`, `Exception/ThrowingCasterException.php` | VarClonerTest 6 of 8 (2 n/a; `testAddCaster` in its own test binary, as `addDefaultCasters()` changes the process's casters) |
| `Data`: `getType()`, `getValue()`, `seek()`, `__get()`, `ArrayAccess`, `count()`, iteration, `__toString()`, `with*()`, `dump()` through a `DumperInterface` | `Cloner/Data.php`, `Cloner/Cursor.php`, `Cloner/DumperInterface.php` | DataTest 4 of 5 (1 n/a) |
| `Caster::castObject()` (visibility prefixes, uninitialized and virtual properties, `__debugInfo()`, anonymous classes, class hierarchy order), `filter()`, `castPhpIncompleteClass()` | `Caster/Caster.php` | CasterTest 4 of 4 |
| `Stub` and the stubs casters return: `CutStub`, `CutArrayStub`, `ConstStub`, `ClassStub`, `LinkStub`, `EnumStub`, `ScalarStub`, `UninitializedStub`, `VirtualStub`, `ClassDumpStub` (from a `ClassInfo`, the file and line, and the static values that changed); `StubCaster` | `Cloner/Stub.php`, `Caster/*Stub.php`, `Caster/StubCaster.php` | DataTest `testStub`, VarClonerTest, StubCasterTest 14 of 14 (`ClassStub` with a `[class, method]` callable and anonymous class names), CliDumperTest `testClassDumpStubNested` |
| `Stub::__serialize()` (`serialize_properties()`: the initialized properties that differ from their defaults, and typed ones without a default) and `unserialize()` of a `Stub` (`allow_unserialize()`, `Stub::from_serialized()`); the casters' subclasses keep the default serialization of all their properties | `Cloner/Stub.php` | StubTest 4 of 4 (`MyStub` as a test object holding a `Stub`); two serialized forms equal PHP 8.4.27's |
| `CliDumper`: keys, strings (multi-line, binary, cut, `maxStringWidth`), control and invisible characters, hashes, references, collapse, the `DUMP_*` flags, ANSI styles and color detection (`NO_COLOR`, `FORCE_COLOR`, `--ansi`, `TERM`), source links (a format, or symfony-error-handler's `FileLinkFormatter` once `error_renderer::var_dumper::install()` ran: `set_file_link_formatter_class()`); output to standard output, a stream, a line callback or a returned string | `Dumper/CliDumper.php`, `Dumper/AbstractDumper.php`, `Dumper/DataDumperInterface.php` | CliDumperTest 12 of 19 (8 n/a; an exception excerpt with a trailing comma), and `testFileLinkFormat` in symfony-error-handler |
| `HtmlDumper`: the JavaScript and CSS header (written once per output; themes, styles, display options as JSON), the dump boundaries and id, HTML styles (references with anchors, titles, ellipses, control and invisible characters, source links, virtual properties), compact or expanded hashes by `maxDepth`, `ImgStub` images, numeric entities for non-ASCII, CSP nonces (static or a closure, separate style nonce); `ImgStub`; `utf8Encode()` from CP1251 | `Dumper/HtmlDumper.php`, `Caster/ImgStub.php` | HtmlDumperTest 13 of 14 (1 n/a); 4 dumps recorded from PHP 8.4.27 (`scripts/record.sh var-dumper-html`, `tests/data/html_dumper.json`) byte for byte |
| `var_dumper` (`VarDumper::dump()`, `setHandler()`), `functions::dump()` (the global `dump()`): the handler and what `dump()` returns (nothing, its one argument, or all of them with labels) | `VarDumper.php`, `Resources/functions/dump.php` | FunctionsTest 5 of 5 |
| `ResourceCaster::castStream()` (the `:stream` default caster): `stream_get_meta_data()` plus the stream context's parameters (`['options' => []]`: php-value has no stream contexts), the `uri` as a `LinkStub` | `Caster/ResourceCaster.php` | http-kernel RequestDataCollectorTest `testCollect` (PHP 8.4.27's meta data and context parameters of a plain file stream) |
| `ExceptionCaster`: `castTraceStub()`, `castFrameStub()` (source excerpts with the caller's signature), `castError()`, `castException()`, `castErrorException()` (trace with the creation place first, file as a `LinkStub`, `@anonymous` class names in the message) for `exception_object::ExceptionObject`, `castFlattenException()`, `castSilencedErrorContext()`, `$srcContext`, `$traceArgs`; `TraceStub`, `FrameStub`, `ArgsStub` | `Caster/ExceptionCaster.php`, `Caster/TraceStub.php`, `Caster/FrameStub.php`, `Caster/ArgsStub.php` | ExceptionCasterTest 27 of 27 (excerpts from `upstream/`'s test file and Twig fixture), Twig template frames, StubCasterTest `testArgsStub*` 4, `traces_match_php` (12 dumps recorded from PHP: `scripts/record.sh var-dumper-traces`) |
| `VarDumperTestTrait`: `assertDumpEquals()`, `assertDumpMatchesFormat()`, `getDump()`, `setUpVarDumper()` | `Test/VarDumperTestTrait.php` | VarDumperTestTraitTest 3 of 3 |
| `DateCaster`: `castDateTime()` (the date with its zone, `@timestamp` in the class, the weekday, "from now" and DST in the title; a subclass of `DateTime` too), `castInterval()`, `castTimeZone()`, `castPeriod()` (the first 3 dates and how many more), as default casters of `DateTimeInterface`, `DateInterval`, `DateTimeZone` and `DatePeriod` (php2rust-date's objects) | `Caster/DateCaster.php` | DateCasterTest 15 of 15 |
| `SplCaster`: `castArrayObject()`/`castArrayIterator()` (properties, storage, flags, iterator class), `castDoublyLinkedList()`, `castFileInfo()` (the path parts and the file's stat, dates in the default time zone; an object whose parent constructor was not called), `castFileObject()` (CSV control, flags, `fstat()` cut to 6 entries, `eof()`, `key()`), `castObjectStorage()`, `castWeakMap()`, `castWeakReference()`, `castOuterIterator()`, `castHeap()`, as default casters of the SPL classes (php2rust-value's `ArrayObject`, `ArrayIterator`, `spl` objects; symfony-finder's `SplFileInfo`/`SplFileObject`) | `Caster/SplCaster.php` | SplCasterTest 9 of 9 |
| `SymfonyCaster`: `castUuid()` (`toBase58`, `toBase32`, `time` of a time-based uid) and `castUlid()` (`toBase58`, `toRfc4122`, `time`), through the uid object's PHP methods (symfony-uid's `UidValue`) | `Caster/SymfonyCaster.php` | SymfonyCasterTest 4 of 4 |
| `ReflectionCaster`: `castClosure()` (the `Closure` default caster) for `reflection::ClosureObject` (signature, `class`, `returnType`, `this`, a method closure shown as `Class::method`, `file` (a `LinkStub`) and `line` (start to end) from the declaration a program gives; other closures keep an empty cast); `castType()`, `castAttribute()`, `castClass()`, `castFunctionAbstract()`, `castClassConstant()`, `castMethod()`, `castParameter()`, `castProperty()` for the `Reflection*` objects of `reflection_objects` (built from a `ClassDescription`: php-value's `ClassInfo` with modifiers, constants, attributes, location, extension) | `Caster/ReflectionCaster.php` | ReflectionCasterTest 26 of 28 (2 n/a: `use (&$b)` references, generators); symfony-form TextDescriptorTest `testDescribeOption`, DebugCommandTest `testDebugCustomFormTypeOption` |
| `DOMCaster`: `castDom()` (each declared property read from the object, nodes cut, `nodeType` as its constant, `baseURI`/`documentURI` as a `LinkStub`, the deprecated properties left uninitialized, the items of a list), `castImplementation()`, `castDocument()`/`castXMLDocument()` (the XML with `formatOutput`), `castHTMLDocument()`, `castException()`, registered for the class names upstream gives (its `Dom\DTDNamedNodeMap` matches no class, so a `Dom\DtdNamedNodeMap` keeps `length` uninitialized, as in PHP); the DOM objects of `dom`, legacy and `Dom\` (PHP 8.4's virtual property lists, `DOMImplementation`, `DOMXPath`, `new DOMText`/`DOMAttr`/`DOMElement`/`DOMProcessingInstruction`, `loadXML()` and `Dom\XMLDocument::createFromString()` by php-dom, `Dom\HTMLDocument::createFromString()` (HTML5, by html5ever) and `createEmpty()` with its node factories, `saveXML()`, `saveHTML()`, `innerHTML`). Trees cannot be changed after they are made; php-dom does not list namespace declarations, so a `loadXML()` element declares the prefixes that some node uses where its parent does not have them (a declaration of an unused prefix is lost) | `Caster/DOMCaster.php` | DOMCasterTest 19 of 19; `dumps_as_php` (27 dumps recorded from PHP 8.4.27: `scripts/record.sh var-dumper-dom`, `tests/data/dom_dumps.json`) byte for byte |
| `XmlReaderCaster::castXmlReader()` (the parser properties as an `EnumStub` of the set ones, the reader's state with empty entries cut, the cut count) for `xml_reader::XmlReader`: PHP's `XMLReader` with `open()`, `close()`, `getParserProperty()`/`setParserProperty()` (`Error` before a document is loaded, `ValueError` for an unknown property) and its virtual properties before the first `read()`; `read()` is not ported | `Caster/XmlReaderCaster.php` | XmlReaderCasterTest 2 of 2; the dumps of a new, opened, configured and closed reader checked against PHP 8.4.27 |
| `IntlCaster` (feature `intl`): `castMessageFormatter()`, `castNumberFormatter()` (attributes, text attributes and symbols as `EnumStub`s; 3 cut with `EXCLUDE_VERBOSE`), `castIntlTimeZone()` (`dst_savings` only where `useDaylightTime()`), `castIntlCalendar()`, `castIntlDateFormatter()` (the calendar object and zone as `CutStub`s with `EXCLUDE_VERBOSE`), `castError()`, for `intl_objects`: `NumberFormatter`, `IntlTimeZone`, `IntlCalendar`/`IntlGregorianCalendar` and `IntlDateFormatter` on compatibility-tools' php2rust-intl(-format) (their getters only); `MessageFormatter` keeps its locale and pattern and formats nothing | `Caster/IntlCaster.php` | IntlCasterTest 6 of 6; the six dumps checked against PHP 8.4.27 on ICU 78.3 (`tests/data/intl_dumps.json`, the calendars' time aside) |
| `SqliteCaster::castSqlite3Result()` (`columnNames` from `numColumns()`/`columnName()`), with `ext::sqlite3` (feature `sqlite`): `SQLite3` (`exec()`, `prepare()`), `SQLite3Stmt::execute()` and `SQLite3Result` on rusqlite | `Caster/SqliteCaster.php`; PHP's sqlite3 extension | SqliteCasterTest |
| `PdoCaster::castPdo()` (the attributes with `ConstStub` labels, `inTransaction`, `errorInfo`, the driver's attributes) and `castPdoStatement()`, with `ext::pdo::PdoObject` (feature `sqlite`): a `sqlite:` connection with PHP's default attributes, `getAttribute()` (the attributes PHP 8.4.27's sqlite driver answers, `IM001` for the others), `setAttribute()`, `exec()`, `errorInfo()` | `Caster/PdoCaster.php`; PHP's PDO and pdo_sqlite | PdoCasterTest |
| `OpenSSLCaster::castOpensslAsymmetricKey()` and `castOpensslCsr()` (feature `openssl`; `castOpensslX509()` is not ported), with `ext::openssl`: `openssl_pkey_new()` (RSA only, `private_key_bits`, default 2048), `openssl_pkey_get_details()` (`bits`, `key`, the `rsa` numbers, `type`), `openssl_csr_new()` (the subject fields of the test, signed with SHA-1) and `openssl_csr_get_subject()` | `Caster/OpenSSLCaster.php`; PHP's openssl extension | OpenSSLCasterTest (2); the request verifies with `openssl req -verify` and PHP reads its subject |
| `CurlCaster::castCurl()`: `curl_getinfo()` of a `CurlHandle` through a hook (`set_curl_getinfo()`) that symfony-http-client installs | `Caster/CurlCaster.php` | CurlCasterTest (in symfony-http-client) |
| `DoctrineCaster`: `castCommonProxy()`, `castOrmProxy()`, `castPersistentCollection()` (`snapshot`, `association` and `typeClass` as `CutStub`s), by class name | `Caster/DoctrineCaster.php` | DoctrineCasterTest (in symfony-doctrine-bridge, on the ORM port's `PersistentCollection`) |
| `Server\Connection` (`write()`: the data and the context providers' context, with `timestamp`, as one `base64_encode(serialize())` line; one retry on a stale socket; `false` when no server answers within 3 s; `tcp://` hosts only), `Server\DumpServer` (`start()` and its `RuntimeException`, `listen()` polling the clients on one thread, the payloads unserialized as `Data` and `Stub` only, upstream's log messages), `ServerDumper` (the wrapped dumper when the server is not reached), `ContextualizedDumper`, `ContextProviderInterface`, `CliContextProvider` (`command_line` from the process arguments, `identifier` by `hash('xxh128')`) and `SourceContextProvider` (`name`, `file`, `line`, `project_dir`, `file_relative`, `file_link`) | `Server/Connection.php`, `Server/DumpServer.php`, `Dumper/ServerDumper.php`, `Dumper/ContextualizedDumper.php`, `Dumper/ContextProvider/*` | ConnectionTest 2 of 3, ServerDumperTest 2 of 2, ContextualizedDumperTest 1 of 1; `RequestContextProvider` is in symfony-http-kernel (RequestContextProviderTest 2 of 2). The fixture server runs in a thread of the test on a free port. The place of a dump is the caller of `ContextualizedDumper::dump()` or `VarDumper::dump()` (`#[track_caller]`), with rustc's relative file path; there are no Twig frames (`file_excerpt` is `false`), so SourceContextProviderTest is n/a; `DumpServer::local_addr()` is Rust only; ConnectionTest `testDumpClassString` is n/a (a class-string dump, as CliDumperTest `testClassString`) |

## Rust shape

- A stub is a PHP object (`StubObject`): its `Stub` properties behind a
  lock and its class (`Kind`), shared by every copy of the value, as the
  cloner's queue and its object map share it.
- `Data` is a PHP object too (`Data::to_value()`), so collectors keep it
  in their `$data` and templates read it with `ArrayAccess`.
- Object handles are `spl_object_id()` numbers kept per live object
  (`cloner::var_cloner::object_id`).
- A class's file and line (the `file`/`line` attributes) come from
  `reflection::register_class`; Rust classes have no PHP file. A
  function's parameters, signature and location (for `ArgsStub` and the
  source excerpts of a trace) come from `reflection::register_function`;
  an unregistered function acts as one PHP cannot reflect.
- `ExceptionCaster::$srcContext`, `$traceArgs` and its cache of source
  excerpts are kept per thread.

## Differences

- PHP references (`&$value`) do not exist in `php2rs_compatibility_tools::value::Value`: no hard
  reference stubs.
- `VarDumper`'s handler is kept per thread (a static property in PHP). Its default handler is a `VarCloner` and a `CliDumper` on standard output: it does not use `ServerDumper` and the context providers (`VAR_DUMPER_FORMAT=server`, a `tcp://` format). `VAR_DUMPER_FORMAT` is read from the environment. `dd()` (it exits the process) is not ported.
- `HtmlDumper` holds a `CliDumper` (it extends it upstream); the `fileLinkFormat` display option is `false` (no `xdebug.file_link_format`), a format string, or a `FileLinkFormatter` callback, which the header's JSON shows as `{}`. The dump id is random, as with `mt_rand()`. The header template is `src/dumper/resources/html_dumper_header.html`, upstream's heredoc.
- `CliDumper::$defaultOutput` is always standard output, and
  `php://output` is standard output too (there is no output buffering).
  The `fileLinkFormat` display option is a `%f`/`%l` format string,
  `file://%f#L%l` by default. Only
  `php://stdout`, `php://stderr` and standard output can be a terminal.
- A class's non-private properties come before its private ones in a
  dump (`ClassInfo` keeps the two apart); PHP keeps declaration order.
- Rust errors are not PHP `\Exception`/`\Error` objects and have no PHP
  trace: `castError()`, `castException()` and `castErrorException()` cast
  an `exception_object::ExceptionObject`, whose file, line and trace
  frames a program gives. `castThrowingCasterException()` is not ported.
- A frame of a Twig template is shown from the template's source when the
  frame has the template object, or when its class was registered with
  `reflection::register_twig_template()` (PHP creates one with
  `unserialize()`).
- `castTimeZone()`'s title is empty: it is the region name from intl's
  `Locale::getDisplayRegion()`, which this port does not have (as in PHP
  without intl). A "from now" that php2rust-date refuses to compute (the
  default time zone an identifier zone other than `UTC`) is a
  `ThrowingCasterException` in the dump.
- `castObjectStorage()` reads the objects and their info from
  `SplObjectStorage::__serialize()`, not from a clone it iterates: the
  same entries, and the storage's position does not move either way.
- Not ported yet: `ReflectionCaster::castReflectionGenerator()`
  (no PHP generators), closure `use` variables, resources other than streams and extensions,
  `Stub::__serialize()`, a class name at the top of a clone as a
  `ClassDumpStub` (no class table),
  `ClassStub::wrapCallable()`, and a `ClassStub` callable other than a
  `[class, method]` pair.
