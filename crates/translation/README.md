# Symfony Translation

Private workspace crate: a port of part of `symfony/translation` v8.1.5
(`d9e1caba`), as installed by symfony/demo. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed by
Symfony. The XLIFF schemas in `resources/schemas/` are the files
symfony/translation ships (OASIS XLIFF 1.2 transitional, 2.0 and 2.2;
W3C `xml.xsd`), under their own notices.

So far: catalogues and catalogue operations, the file loaders, and the
`Translator` with its catalogue cache (the XLIFF and Qt loaders were
PLAN.md gate X3). Catalogue operation stage: [m5-a-translation-catalogue.md](../../docs/milestones/m5-a-translation-catalogue.md).
Stage logs: [m1-c-xml-x3-xliff.md](../../docs/milestones/m1-c-xml-x3-xliff.md),
[m1-c-xml-x3-qt.md](../../docs/milestones/m1-c-xml-x3-qt.md).

| Contract | Source | Evidence |
|---|---|---|
| MessageCatalogue: messages by domain with `+intl-icu` domains (`all()`, `get()`, `set()`, `add()`, `replace()`, `has()`, `defines()`, `getDomains()`), metadata and catalogue metadata (get, set, delete, merged by `addCatalogue()`), resources keyed by their text, fallback catalogues with both circular-reference checks; PHP's array keys (integer strings are integers) and order | `MessageCatalogue.php`, `MessageCatalogueInterface.php`, `MetadataAwareInterface.php`, `CatalogueMetadataAwareInterface.php` | MessageCatalogueTest (18 of 18) plus Catalogue/MessageCatalogueTest (1 of 1); every recorded catalogue |
| Catalogue operations: same-locale validation; lazy cached domain union and per-domain all/new/obsolete batches; source values win on shared ids, with fallback-aware membership; ICU domains processed separately in source/target order; source per-message metadata and target catalogue metadata; shared result/input handles, value-copy batches; all/new/obsolete ICU migration including metadata, native invalid-batch exception and MessageFormatter-absent early return; results carry no input resources or fallbacks | `Catalogue/OperationInterface.php`, `Catalogue/AbstractOperation.php`, `Catalogue/MergeOperation.php`, `Catalogue/TargetOperation.php` | MergeOperationTest 12 of 12; TargetOperationTest 13 of 13 (including inherited tests); 528 oracle scenarios / 7,782 calls |
| XliffUtils: `getVersionNumber()` (first `xliff` element by local name, first `version` attribute by local name, else `1.2`), `validateSchema()` against the 1.2, 2.0 (also for 2.1) and 2.2 schemas with `xml.xsd` supplied for the rewritten URL only, `getErrorsAsString()` (every line `ERROR`, as upstream's level comparison gives), `getFileUrl()` | `Util/XliffUtils.php` | XliffUtilsTest (2 of 4, 2 n/a); recorded `file_urls`, `versions`, every validation error text |
| `TranslatableMessage`: the message, parameters and domain; `trans()` translates the parameters that are translatable themselves; a PHP object with upstream's getters | `TranslatableMessage.php` | symfony-twig-bridge `translation_extension_recorded` (`t()` recorded from PHP) |
| XliffFileLoader: XML strings and files, the wrapper rules of `stream_is_local()` / `file_exists()` / `is_file()`, XmlUtils errors wrapped in InvalidResourceException with their code, schema errors; XLIFF 1.2 (resname, the needs-translation rule, notes with `priority` and `from`, target attributes, ids, `prop` catalogue metadata, several files) and XLIFF 2 (names, segments, segment and target attributes, notes, `mda:meta`, pgs units built into ICU messages in the `+intl-icu` domain); SimpleXML's view of the document; targets and notes converted to the document's encoding as `mb_convert_encoding()` does, its ValueError for names it does not know; the TypeError a pgs unit with notes raises; symfony/config's `FileResource` for a file | `Loader/XliffFileLoader.php`, `Loader/LoaderInterface.php` | XliffFileLoaderTest (31 of 31); 260 recorded loads (2 listed) |
| QtFileLoader: the same wrapper rules without `is_file()`, XmlUtils's `loadFile()` errors as `Unable to load "%s".` with the code and previous exception, the domain pasted unescaped into `//TS/context/name[text()="%s"]` (php-dom's XPath subset; an invalid expression finds nothing), exactly one match, every `message` under its TS by local name, first `translation` and `source` text content, truthy translations only, PHP's array keys, the `\Error` for a name with no next sibling (internal errors left on), symfony/config's `FileResource` | `Loader/QtFileLoader.php` | QtFileLoaderTest (5 of 5); 96 recorded loads (1 listed), 38 recorded `evaluate()` calls (1 refused) |
| `TranslatorPass` (feature `dependency-injection`): the `translation.loader` tags into the translator's loader locator and loader ids and the reader's `addLoader()` calls, the constraint visitor's constraint names (from the definitions whose class extends `Constraint`), the twig default path and template paths of the debug and extract commands | `DependencyInjection/TranslatorPass.php` | TranslatorPassTest (4 of 4) |
| `ArrayLoader` (nested keys joined with `.`, `null` values left out) and `FileLoader`: a local, existing file (the stream wrapper rules of the XLIFF loader), `null` as no messages, another value that is not an array refused with `Unable to load file "%s".`, a `FileResource` for the file. `LoaderInterface::load_value()` takes the `mixed` resource the translator passes | `Loader/ArrayLoader.php`, `Loader/FileLoader.php`, `Loader/LoaderInterface.php` | the loader tests below |
| `YamlFileLoader` (symfony-yaml, `PARSE_CONSTANT`; parse errors as `The file "%s" does not contain valid YAML: ...`), `PhpFileLoader` (the file read as data: `return [...]` of literals; other PHP code is refused), `JsonFileLoader` (upstream's JSON error texts), `CsvFileLoader` (`fgetcsv()` with an empty escape character, `setCsvControl()`), `IniFileLoader` (`parse_ini_file($file, true)` without PHP constants), `PoFileLoader` (fuzzy entries skipped, contexts discarded, plural forms with `-` for a missing one, `stripcslashes()`), `MoFileLoader` (both byte orders, plural ids and forms, empty translations dropped) | `Loader/{Yaml,Php,Json,Csv,Ini,Po,Mo}FileLoader.php` | YamlFileLoaderTest (6), PhpFileLoaderTest (3), JsonFileLoaderTest (4), CsvFileLoaderTest (5), IniFileLoaderTest (3), PoFileLoaderTest (11), MoFileLoaderTest (5; its binary fixtures are read from `upstream/`) |
| `LocaleFallbackProvider`: ICU parent locales (`Resources/data/parents.json`, upstream's `parents.php` as JSON), then the last sub-tag dropped with `locale_parse()`/`locale_compose()`, then the ultimate fallbacks; `validateLocale()` | `LocaleFallbackProvider.php`, `Resources/data/parents.php` | LocaleFallbackProviderTest (10) |
| `MessageFormatter` (through `IdentityTranslator` by default), `IntlFormatter` (PHP's `\MessageFormatter` from php2rust-intl-format: parameter names trimmed of `%{ }`, upstream's "Invalid message format" and "Unable to format message" errors with ICU's code and message); `IdentityTranslator` (translation-contracts' `TranslatorTrait`) | `Formatter/MessageFormatter.php`, `Formatter/IntlFormatter.php`, `Formatter/*Interface.php`, `IdentityTranslator.php` | MessageFormatterTest (1), IntlFormatterTest (4 of 4), IdentityTranslatorTest (12) |
| `Translator`: loaders, resources by locale, locale validation, fallback catalogues, global parameters (translatable ones translated per locale), `TranslatableMessage` parameters, the ICU formatter for `+intl-icu` domains; with a cache directory, the catalogue files upstream writes (byte for byte), read back as data, their names from `xxh128` of `serialize($cacheVary)`; `TranslatorSubclass` hooks for a subclass's `initializeCatalogue()` and `doLoadCatalogue()` | `Translator.php`, `TranslatorBagInterface.php` | TranslatorTest (38 of 38), TranslatorCacheTest (8 of 8); tests/recorded_translator.rs (`scripts/record.sh translation-translator`) |
| The reader and extractor services as PHP objects (feature `dependency-injection`): `translation.reader` (`addLoader()` of loader objects), `translation.extractor` (`ChainExtractor`, `addExtractor()`), with `php-ast` `translation.extractor.php_ast` (its tagged visitors read at the first `extract()`) and the three visitors (the constraint visitor's class names as its argument); upstream's `TypeError` for an argument of the wrong type | `Reader/TranslationReader.php`, `Extractor/ChainExtractor.php`, `Extractor/PhpAstExtractor.php`, `Extractor/Visitor/*.php` | FrameworkBundle's functional TranslationDebugCommandTest |
| `DataCollectorTranslator`: decorates a `TranslatorBag` (a translator with catalogues and a locale: `Translator`, FrameworkBundle's), records each `trans()` (locale, fallback locale, domain, id, translation, parameters, state, `transChoiceNumber`), `reset()`, `getFallbackLocales()`, `getGlobalParameters()`, `warmUp()`; its container constructor (feature `dependency-injection`, `translator.data_collector`) forwards other methods to the decorated object (`__call()`) | `DataCollectorTranslator.php` | DataCollectorTranslatorTest (2 of 2) |
| Dumpers: `FileDumper` (a trait; one file per domain from the relative path template, the `+intl-icu` messages in a file of their own, upstream's errors), `CsvFileDumper` (`fputcsv()` with `\` as escape), `IniFileDumper`, `JsonFileDumper` (`JSON_PRETTY_PRINT` or `json_encoding`), `PhpFileDumper` (`var_export()`), `YamlFileDumper` (`as_tree` through `ArrayConverter`, `inline`), `PoFileDumper` (comments, flags, sources; standard plural forms as `msgid_plural`, upstream's interval pattern), `QtFileDumper`, `MoFileDumper`, `IcuResFileDumper` and `XliffFileDumper` (1.2 and 2.0: notes, target and segment attributes, catalogue metadata, `xxh128` unit ids); `saveXML()` with `formatOutput` is a small writer of this crate (`php::xml_writer`) | `Dumper/*.php` (12 files) | CsvFileDumperTest (1), FileDumperTest (3), IcuResFileDumperTest (1), IniFileDumperTest (1), JsonFileDumperTest (2), MoFileDumperTest (1), PhpFileDumperTest (1), PoFileDumperTest (3), QtFileDumperTest (1), XliffFileDumperTest (9), YamlFileDumperTest (2); the binary `.mo` and `.res` fixtures are read from `upstream/` |
| `ArrayConverter::expandToTree()` | `Util/ArrayConverter.php` | ArrayConverterTest (1, 4 cases) |
| `TranslationWriter` (`TranslationWriterInterface` with `getFormats()`), `TranslationReader` (files found recursively, sorted by path), `ExtractorInterface` (a `Resource` is a path or a list of paths), `ChainExtractor`, `AbstractFileExtractor` (a trait) | `Writer/*.php`, `Reader/*.php`, `Extractor/ExtractorInterface.php`, `Extractor/ChainExtractor.php`, `Extractor/AbstractFileExtractor.php` | TranslationWriterTest (4); the reader and extractors through FrameworkBundle's translation commands |
| `PhpAstExtractor` (feature `php-ast`): PHP files parsed with [mago-syntax](https://crates.io/crates/mago-syntax) in place of nikic/php-parser (a file with a syntax error is refused with mago's message, a `RuntimeException`), the visitors called children first (php-parser's `leaveNode()` order), class names resolved as php-parser's `NameResolver` does (namespace, `use` imports, aliases); `canBeExtracted()` (upstream's pattern), the `*.php` files of a directory through symfony-finder; `TransMethodVisitor`, `TranslatableMessageVisitor` and `ConstraintVisitor` with upstream's argument rules (positions, named arguments, `array_filter()` of named values, the options array of a constraint), string values of literals, concatenations, inline assignments and class constants (`with_constants()`: the constants PHP would find by reflection), sources `file:line` | `Extractor/PhpAstExtractor.php`, `Extractor/Visitor/*.php` | PhpAstExtractorTest (3 of 3; the PHP fixtures are read from `upstream/`) |
| `lint:xliff` (feature `console`): files, directories (walked as `lint:yaml` walks them) and STDIN; the strict and lax file-name rules for `target-language` (case-insensitive, `-` or `_`); parse errors (php-dom's, in libxml's order and positions) followed by the schema's, and libxml's `The document has no document element.` for a document that does not parse; txt, json and github formats; directory and readable providers | `Command/XliffLintCommand.php` | XliffLintCommandTest (14 of 14); 193 recorded runs (`scripts/record.sh translation-xliff-lint`) |
| `lint:translations`: every message of each locale (`--locale`, default the enabled locales) and domain translated through the translator, translation exceptions collected; the Locale/Domains/Valid? table, one section per invalid domain with its keys and errors; completion of `--locale` | `Command/TranslationLintCommand.php` | TranslationLintCommandTest (2 of 2) |
| `PseudoLocalizationTranslator`: accents (upstream's `strtr()` table), expansion with `~` words drawn by `mt_rand()` (php2rust-value's MT19937, so `mt_srand()` gives PHP's words), brackets, `parse_html` through php2rust-dom-html (`loadHTML()` of the numeric-entity text; tags kept, localizable attributes changed between their entities; no external entity loaded); `getCatalogue()`/`getCatalogues()` with upstream's `LogicException` for a translator that is not a bag | `PseudoLocalizationTranslator.php` | PseudoLocalizationTranslatorTest (3 of 3, 16 + 3 cases) |
| The exceptions the loaders and providers throw (`IncompleteDsnException`, `MissingRequiredOptionException`, `UnsupportedSchemeException` among the classes of `Error`); `ProviderException` with its response (a PHP object whose `getInfo('debug')` gives the debug text, `''` for `null`) | `Exception/*.php` (11 files) | ProviderExceptionTest (2), UnsupportedSchemeExceptionTest (2, 7 cases; no provider bridge is ported, so each known scheme asks to install its package) |
| `TranslatorBag` (`TranslatorBagInterface`): catalogues by locale, `addCatalogue()` merging the catalogue the bag had, `getCatalogue()` adding an empty one for a locale it does not have (also when another bag's `diff()`/`intersect()` asks), `diff()` (new messages of a `TargetOperation`) and `intersect()` (its messages that are not new) | `TranslatorBag.php`, `TranslatorBagInterface.php` | TranslatorBagTest (4 of 4) |
| Providers: `Dsn` (`parse_url()`, `parse_str()` options in order, `rawurldecode()`d user and password, upstream's messages), `ProviderInterface`, `ProviderFactoryInterface`, `AbstractProviderFactory` (`supports()`, `getUser()`/`getPassword()` with `IncompleteDsnException`), `NullProvider`, `NullProviderFactory`, `FilteringProvider` (empty locales left out, `array_intersect()` of locales and domains), `TranslationProviderCollection` and its factory (`fromConfig()`, `fromDsnObject()`) | `Provider/*.php` (10 files), `Exception/UnsupportedSchemeException.php` | DsnTest (5, 22 cases), FilteringProviderTest (1), NullProviderFactoryTest (2), TranslationProviderCollectionTest (6) |
| `StaticMessage` (a `TranslatableInterface` that is not translated); `TranslatableMessage` translated by a `Translator` | `StaticMessage.php`, `TranslatableMessage.php` | StaticMessageTest (1), TranslatableTest (2, 6 cases) |
| `LoggingTranslator`: decorates a `TranslatorBag`; a warning for a message no catalogue has, a debug message for one a fallback catalogue answers and for a locale change; `__call()` is not ported | `LoggingTranslator.php` | LoggingTranslatorTest (1) |
| `TranslationDataCollector` (feature `data-collector`): the translator's locale, fallback locales and global parameters, and late the collected messages merged by locale, domain and id (count, non-empty parameters), the count of each state, cloned as var-dumper `Data` | `DataCollector/TranslationDataCollector.php` | TranslationDataCollectorTest (3 of 3) |

Vectors: `scripts/record.sh translation-xliff` runs
`oracle/recorders/translation_xliff.php` and writes `tests/data/xliff.json`,
which `tests/recorded_xliff.rs` replays; `scripts/record.sh translation-qt`
runs `oracle/recorders/translation_qt.php` and writes `tests/data/qt.json`,
which `tests/recorded_qt.rs` replays.

Catalogue vectors: `scripts/record.sh translation-catalogue` runs
`oracle/recorders/translation_catalogue.php` into `tests/data/catalogue.json`
and `catalogue_no_intl.json`; `tests/recorded_catalogue.rs` checks ordered
arrays, exception classes/text and result snapshots. The second recording
loads the pinned classes directly under `php -n` to avoid Composer's intl
polyfill and exercise the actual MessageFormatter-absent branch.

The operation constructors accept the existing `MessageCatalogue` handles;
custom PHP implementations of MessageCatalogueInterface are not claimed.
The `catalogue::OperationInterface` trait exposes the five operation methods.
`Batch::{All, New, Obsolete}` selects migration, and `intl_available` carries
the build-time MessageFormatter capability. The byte-string batch boundary
preserves upstream's delayed invalid-batch check (empty catalogues and a
missing formatter do not throw).

Differences from PHP, all stated:
- symfony/config's `FileResource` does not resolve two names as PHP does,
  so loading them fails with its "does not exist" InvalidArgumentException
  where PHP adds the resource: `foo://bar` (PHP's `realpath()` reads it as
  the relative path `foo:/bar`) and a `file://localhost/…` URL (PHP's
  `file_exists()` reads it). Listed in `tests/recorded_xliff.rs` and
  `tests/recorded_qt.rs` (`is_known()`); the fix belongs in symfony-config.
- QtFileLoader: a domain that makes the XPath expression valid but
  outside php-dom's subset (for example with a `p:name` step) is refused
  (`Class::Refused`); PHP would evaluate it.
- A `phar://` URL into an existing archive is refused (`Class::Refused`);
  PHP would read the archive.
- A document php-dom cannot validate (a construct outside its schema
  feature set) is an InvalidResourceException carrying php-dom's refusal
  text, as PLAN.md decision 14 does for parse refusals.
- No PHP warnings: an unknown stream wrapper (`foo://`) is a plain path,
  as in PHP, without its warning.
- A fallback catalogue's link to its parent is weak; PHP keeps the parent
  alive.
- ICU number and date skeletons (`::` styles) and `spellout`/`ordinal`/
  `duration` styles in an ICU message are refused (`LogicException`, not
  supported by this port); see php2rust-intl-format's README.
- `PhpFileLoader` and the translator's cache read PHP files as data; a
  file with other PHP code is refused (`Class::Refused`) with its line and
  column. Upstream's static cache of included files is not kept.
- A parameter is translated when it is a `TranslatableMessage`; another
  class's `TranslatableInterface` object is not seen.
- `IniFileLoader` keeps a bare word as it is where PHP would replace a PHP
  constant of that name.
