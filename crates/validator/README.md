# Symfony Validator

Private workspace crate: a port of `symfony/validator` v8.1.9 (`020b0f92`),
as installed by symfony/demo. It holds the core (constraints, violations,
the execution context, the violation builder, the validator interfaces
and the test case that constraint tests use), the simplest constraints,
and the class metadata with its factory and loaders. MIT; Symfony source and tests copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony or PHP.

```rust
use std::sync::Arc;

use php_value::Value;
use symfony_validator::constraints::not_null::{NotNull, NotNullValidator};
use symfony_validator::test::ConstraintValidatorTestCase;

let mut test = ConstraintValidatorTestCase::new(|| Arc::new(NotNullValidator));
test.validate(&Value::Null, &NotNull::default_constraint()).unwrap();
assert_eq!(test.context.get_violations().count(), 1);
```

| Contract | Source | Evidence |
|---|---|---|
| `Constraint`: lazy `groups` (`['Default']` on first read), `payload`, `addImplicitGroupName()`, `validatedBy()`, `getTargets()`, `getErrorName()` | `Constraint.php` | ConstraintTest (8) |
| `ConstraintViolation`: getters, `__toString()`, a string or `\Stringable` message; `ViolationObject`, a violation as a PHP object (the cause of a form error); `assertEquals()` compares causes by value | `ConstraintViolation.php`, `ConstraintViolationInterface.php` | ConstraintViolationTest (9) |
| `ConstraintViolationList`: PHP array offsets, `addAll()`, `findByCodes()`, `createFromMessage()`, `__toString()` | `ConstraintViolationList.php`, `ConstraintViolationListInterface.php` | ConstraintViolationListTest (9) |
| `ConstraintViolationBuilder`: paths, parameters, plural, code, cause, translation domain or none | `Violation/*.php` | ConstraintViolationBuilderTest (6) |
| `ExecutionContext` and its factory: the node, groups, constraint, the validated-objects caches, object cache keys | `Context/*.php` | the constraint validator tests below |
| `ConstraintValidator`'s `formatValue()`, `formatValues()`, `formatTypeOf()`; `PRETTY_DATE` writes the `en` form of ICU 72 and later whatever the default locale is (no ICU date formatter here) | `ConstraintValidator.php` | ConstraintValidatorTest (1); the constraint validator tests below |
| `ConstraintValidatorFactory`: validators by `validatedBy()`, cached; given instances by class | `ConstraintValidatorFactory.php` | ConstraintValidatorFactoryTest (2); used by the test case |
| `ConstraintValidatorTestCase`, `ConstraintViolationAssertion`, `AssertingContextualValidator`; `GroupSequence` | `Test/ConstraintValidatorTestCase.php`, `Constraints/GroupSequence.php` | ConstraintValidatorTestCaseTest (2), GroupSequenceTest (1); used by the tests below |
| `NotNull`, `IsNull`, `Blank`, `NotBlank` (with `allowNull` and a normalizer), `IsTrue`, `IsFalse`, `Valid`, `Callback` (closures, and methods whose bodies the program registers) | `Constraints/*.php` | NotNullValidatorTest (2), IsNullValidatorTest (3), BlankValidatorTest (3), NotBlankValidatorTest (8), IsTrueValidatorTest (3), IsFalseValidatorTest (3), CallbackValidatorTest (15) |
| `Composite` (nested constraints checked, groups merged or checked, implicit groups forwarded), `All`, `Collection` (fields as `Required` or `Optional`; arrays and `\Traversable&\ArrayAccess` objects), `Required`, `Optional` | `Constraints/Composite.php`, `All*.php`, `Collection*.php`, `Existence.php`, `Required.php`, `Optional.php` | CompositeTest (15), AllTest (4), CollectionTest (12) |
| `Length` (bytes, code points, graphemes; charset check; normalizer) | `Constraints/Length.php`, `LengthValidator.php` | LengthTest (7), LengthValidatorTest (20) |
| `Range` (numbers and dates; `min`/`max` or property paths read with symfony-property-access, an uninitialized property as no limit; string limits converted to the value's date class, relative to a `ClockInterface` when one is given); `formatValue()`'s `PRETTY_DATE` | `Constraints/Range.php`, `RangeValidator.php`, `ConstraintValidator.php` | RangeTest (6 of 7, 1 n/a), RangeValidatorTest (48) |
| `AbstractComparison` and its validator (a `value` or a `propertyPath` read with symfony-property-access; string values converted to the value's date class, relative to a `ClockInterface` when one is given): `LessThan`, `LessThanOrEqual`, `GreaterThan`, `GreaterThanOrEqual`, `EqualTo`, `NotEqualTo`, `IdenticalTo`, `NotIdenticalTo` (PHP's `<`, `<=`, `==`, `===` on php-value), `Positive`, `PositiveOrZero`, `Negative`, `NegativeOrZero` (validated by their parent's validator), `DivisibleBy` | `Constraints/AbstractComparison*.php`, `ZeroComparisonConstraintTrait.php`, `LessThan*.php`, `GreaterThan*.php`, `EqualTo*.php`, `NotEqualTo*.php`, `IdenticalTo*.php`, `NotIdenticalTo*.php`, `Positive*.php`, `Negative*.php`, `DivisibleBy*.php` | LessThanValidatorTest (11), LessThanOrEqualValidatorTest (12), GreaterThanValidatorTest (15), GreaterThanOrEqualValidatorTest (11), EqualToValidatorTest (11), NotEqualToValidatorTest (11), IdenticalToValidatorTest (11), NotIdenticalToValidatorTest (11), NotIdenticalToTest (2), DivisibleByValidatorTest (10) |
| `Type` (PHP types, `ctype_*` classes and class names; `callable` only for closures and `__invoke()` objects), `Count` (arrays and `\Countable`; `divisibleBy` through `DivisibleBy` in context), `Choice` (choices or a callback: a closure, or a function or method whose body the program registers with `choice::register_function()` / `register_method()`; `multiple`, `min`, `max`, `match`), `Regex` (`preg_match()` from php-pcre, `getHtmlPattern()`), `Email` (the HTML5 modes; `strict` with feature `email-strict`) | `Constraints/Type*.php`, `Count.php`, `CountValidator.php`, `Choice*.php`, `Regex*.php`, `Email*.php` | TypeValidatorTest (7), TypeTest (2), CountValidatorArrayTest (12), CountValidatorCountableTest (12), ChoiceValidatorTest (20), RegexTest (6), RegexValidatorTest (7), EmailTest (6), EmailValidatorTest (17), CollectionTest (12), RecursiveValidatorTest (85 of 87, 2 n/a) |
| `Luhn`, `CardScheme`, `Iban` (the country formats and the mod-97 check), `Isbn`, `Issn`, `Isin` (`Luhn` checked by the context's validator), `Uuid` (strict and loose forms, versions, a normalizer), `Ulid` (base 32, base 58, RFC 4122), `Hostname` (`filter_var()` `FILTER_VALIDATE_DOMAIN` with `FILTER_FLAG_HOSTNAME` in `php::filter_domain`, recorded from PHP), `Url` (the upstream pattern through php-pcre; host from php-value's `parse_url()`) | `Constraints/Luhn*.php`, `CardScheme*.php`, `Iban*.php`, `Isbn*.php`, `Issn*.php`, `Isin*.php`, `Uuid*.php`, `Ulid*.php`, `Hostname*.php`, `Url*.php` | LuhnValidatorTest (5), CardSchemeTest (2), CardSchemeValidatorTest (7), IbanValidatorTest (10), IsbnValidatorTest (10), IssnValidatorTest (8), IsinValidatorTest (6), UuidTest (2), UuidValidatorTest (13), UlidTest (2), UlidValidatorTest (10), HostnameValidatorTest (12), UrlTest (3), UrlValidatorTest (18) |
| `Ip` (`filter_var()` `FILTER_VALIDATE_IP` with family and range flags in `php::filter_ip`, recorded from PHP), `Cidr`, `MacAddress` (`FILTER_VALIDATE_MAC` in `php::filter_mac`, recorded from PHP), `CssColor` (the upstream patterns through php-pcre) | `Constraints/Ip*.php`, `Cidr*.php`, `MacAddress*.php`, `CssColor*.php` | IpTest (2), IpValidatorTest (26), CidrTest (7), CidrValidatorTest (11), MacAddressTest (2), MacAddressValidatorTest (34), CssColorTest (2), CssColorValidatorTest (25) |
| `Date`, `Time` (the upstream patterns read without a regex engine; `checkdate()` rules), `Week` (ISO 8601 weeks; `mktime()`'s two-digit year rule for the number of weeks), `Json` (`json_validate()` = php-value's `json_decode()` at depth 512), `Unique` (`===` over the elements or chosen fields; a `ValueNormalizer` for any value; arrays and `\IteratorAggregate`) | `Constraints/Date.php`, `DateValidator.php`, `Time*.php`, `Week*.php`, `Json*.php`, `Unique*.php` | DateValidatorTest (7), TimeValidatorTest (10), WeekTest (8), WeekValidatorTest (9), JsonValidatorTest (2), UniqueValidatorTest (20) |
| `Sequentially` (the nested constraints in order, until one raises a violation), `Country`, `Language` (alpha-2 or alpha-3 codes), `Currency`: codes looked up in symfony-intl's data | `Constraints/Sequentially*.php`, `Country*.php`, `Language*.php`, `Currency*.php` | SequentiallyTest (4), SequentiallyValidatorTest (3), CountryValidatorTest (9), LanguageValidatorTest (9), CurrencyValidatorTest (7) |
| `AtLeastOneOf` (each nested constraint of the context's group validated in a clone of the context; one violation with the translated base message and each failed constraint's last message, or `messageCollection` for `All` and `Collection`) | `Constraints/AtLeastOneOf.php`, `AtLeastOneOfValidator.php` | AtLeastOneOfTest (4), AtLeastOneOfValidatorTest (9) |
| `Bic` (8 or 11 alphanumeric characters, a country symfony-intl's `Countries` knows or a territory that uses another country's IBANs, upper case in `strict` mode; the country of an `iban` given or read with symfony-property-access from `ibanPropertyPath`) | `Constraints/Bic.php`, `BicValidator.php` | BicValidatorTest (20) |
| `Timezone` (`DateTimeZone::listIdentifiers()` from php-date, for a zone mask or a country, or symfony-intl's `Timezones` IDs filtered by the zone constants' prefixes; `intlCompatible`: `IntlTimeZone::createTimeZone()->getID()` from php-intl, which refuses a `GMT` offset with non-ASCII digits), `Locale` (`Locale::canonicalize()` from php-intl, which refuses BCP 47 extension forms such as `en-u-US`, then symfony-intl's `Locales::exists()`) | `Constraints/Timezone.php`, `TimezoneValidator.php`, `Locale.php`, `LocaleValidator.php` | TimezoneTest (5), TimezoneValidatorTest (14), LocaleValidatorTest (10) |
| `Expression` (symfony-expression-language with `value`, `this`, `context` and the `values`; `is_valid()` from `ExpressionLanguageProvider`, compiled as upstream; `negate`), `ExpressionSyntax` (`lint()`, unknown variables allowed unless `allowedVariables` is set; `service`), `When` (an expression or a closure given the object; `constraints` or `otherwise` validated in the context). `context` is the execution context as a PHP object with `getRoot()`, `getValue()`, `getObject()`, `getGroup()`, `getClassName()`, `getPropertyName()`, `getPropertyPath()`; constraints in `values` are `validator::ConstraintObject`s | `Constraints/Expression.php`, `ExpressionValidator.php`, `ExpressionLanguageProvider.php`, `ExpressionSyntax*.php`, `When*.php` | ExpressionTest (2), ExpressionValidatorTest (18), ExpressionSyntaxTest (3), ExpressionSyntaxValidatorTest (9), WhenTest (3 of 4, 1 n/a), WhenValidatorTest (17), WhenWithoutExpressionLanguageTest (1 of 2, 1 n/a) |
| `File` (a path, an http-foundation `File` or `UploadedFile`: upload errors, existence, readability, file name charset (the charsets of `Length`) and length in bytes, code points or graphemes, empty files, `maxSize` with decimal or binary units, `extensions` and `mimeTypes` (wildcards); objects answer `getPathname()`, `getMimeType()` and the `UploadedFile` methods by name; other paths get their MIME type from symfony-mime's `MimeTypes`; `UploadedFile::getMaxFilesize()` uses PHP's default ini values) | `Constraints/File.php`, `FileValidator.php` | FileTest (12), FileValidatorPathTest (27), FileValidatorObjectTest (26) |
| `Image` (a `File` with `image/*` by default; width, height, pixels, ratio, square/landscape/portrait; sizes from `getimagesize()` for GIF, JPEG, PNG, BMP and WebP, written from recorded PHP answers (`php::getimagesize`; other types PHP reads are an `Unsupported` error); SVG sizes from `width`, `height` and `viewBox` with units; `detectCorrupted` is upstream's `LogicException` for PHP without GD) | `Constraints/Image.php`, `ImageValidator.php` | ImageTest (1), ImageValidatorTest (26 of 27, 1 n/a: GD), getimagesize vectors (314) |
| `Video` (a `File` with `video/*` by default; streams, codec, container, width, height, pixels, ratio and orientation from the `ffprobe` binary run with upstream's arguments through `std::process::Command`; `new Video()` needs `ffprobe` on the `PATH`, as upstream) | `Constraints/Video.php`, `VideoValidator.php` | VideoTest (1), VideoValidatorTest (25) |
| `NotCompromisedPassword` (the SHA-1 range request with `Add-Padding: true`, threshold, `skipOnError`, custom endpoint, a non-UTF-8 charset converted first; the HTTP client is symfony-http-client's with feature `http-client`, else validating gives upstream's `LogicException`; an HTTP client exception passes through with its contract interfaces) | `Constraints/NotCompromisedPassword.php`, `NotCompromisedPasswordValidator.php` | NotCompromisedPasswordTest (2), NotCompromisedPasswordValidatorTest (15) |
| `Compound` (a subclass is built with its name and the constraints its `getConstraints()` returns; nested groups reset and propagated as upstream) and `CompoundValidator`; `Test\CompoundConstraintTestCase` (PHPUnit's `ExpectationFailedException` is `Failure::ExpectationFailed`) | `Constraints/Compound.php`, `CompoundValidator.php`, `Test/CompoundConstraintTestCase.php` | CompoundTest (3), CompoundValidatorTest (2), CompoundConstraintTestCaseTest (6) |
| `PasswordStrength` (minimum score 1-4; `estimateStrength()` over the distinct bytes and their character classes, or an estimator closure given to the validator) | `Constraints/PasswordStrength.php`, `PasswordStrengthValidator.php` | PasswordStrengthTest (4), PasswordStrengthValidatorTest (3), PasswordStrengthValidatorWithClosureTest (2) |
| `Xml` (size limit, well-formedness through php-dom's `loadXML()`, an XSD schema through `schemaValidateSource()`; feature `xml`, else `new Xml()` gives upstream's `LogicException`; a schema that does not parse is the invalid XSD file; `schemaFlags` change nothing, php-dom never reads the network) and `Yaml` (symfony-yaml's parser with the flags; feature `yaml`; the deprecation-to-`ParseException` handler is not ported: the Rust `unserialize()` runs no user code) | `Constraints/Xml.php`, `XmlValidator.php`, `Yaml.php`, `YamlValidator.php` | XmlTest (5), XmlValidatorTest (9), YamlTest (1), YamlValidatorTest (4 of 5) |
| `Charset` (`encodings` as a name or a list; `php::mb_detect_encoding` = PHP's strict `mb_detect_encoding()` for `ASCII`, `UTF-8` and `ISO-8859-1`, from recorded answers: a non-ASCII string valid as both UTF-8 and ISO-8859-1 is refused, PLAN.md decision 25) | `Constraints/Charset.php`, `CharsetValidator.php` | CharsetTest (4), CharsetValidatorTest (3), detection vectors (1,085) |
| `DateTime` (a string that php-date's `createFromFormat()` reads in the format without errors; its warnings give the invalid date or time codes; `+` allows trailing data; a format or zone php-date does not read is an `Unsupported` error) | `Constraints/DateTime.php`, `DateTimeValidator.php` | DateTimeTest (1), DateTimeValidatorTest (8) |
| `WordCount` (`min`, `max`, a `locale`; the non-blank parts between word boundaries from `php::word_parts`, PHP's `IntlBreakIterator::createWordInstance()` written on ICU4X's `icu_segmenter` and checked on recorded ICU 78.3 answers: a run of hiragana can split differently (PLAN.md decision 24), and the `en_US_POSIX` locale is refused) | `Constraints/WordCount.php`, `WordCountValidator.php` | WordCountTest (11), WordCountValidatorTest (4), word part vectors (396) |
| `NoSuspiciousCharacters` (`checks`, `restrictionLevel`, `locales` or the validator's default locales; `php::spoofchecker` = PHP's `Spoofchecker` written from UTS #39 on ICU4X properties, NFD and likely subtags, checked on recorded ICU 78.3 answers: 9,797 `isSuspicious()` cases, 51,095 restriction levels, 954 locale lists; the characters that hide U+0307 are a recorded table) | `Constraints/NoSuspiciousCharacters.php`, `NoSuspiciousCharactersValidator.php` | NoSuspiciousCharactersValidatorTest (4), Spoofchecker vectors (9) |
| `YamlFileLoader`, `XmlFileLoader` (feature `yaml`: symfony-yaml with `PARSE_CONSTANT`; feature `xml`: symfony-config's `XmlUtils::loadFile()` with `constraint-mapping-1.0.xsd`), `YamlFilesLoader`, `XmlFilesLoader`, `FilesLoader`, `FileLoader`, `AbstractLoader` (namespace aliases; `newConstraint()` builds through `constraints::arguments`, an options array unpacked as the arguments) | `Mapping/Loader/AbstractLoader.php`, `FileLoader.php`, `FilesLoader.php`, `YamlFile*Loader.php`, `XmlFile*Loader.php` | YamlFileLoaderTest (10 of 11), XmlFileLoaderTest (9), FilesLoaderTest (2) |
| `AllValidator` and `CollectionValidator` on arrays, `\ArrayObject` and an `\ArrayAccess` class (`offsetExists()` called as a method) | `Constraints/AllValidator.php`, `CollectionValidator.php` | AllValidatorTest (4), CollectionValidatorArrayTest (20), CollectionValidatorArrayObjectTest (20), CollectionValidatorCustomArrayObjectTest (20) |
| `GenericMetadata`, `ClassMetadata`, `PropertyMetadata`, `GetterMetadata`: constraints by group, targets checked (nested ones too), `Traverse`, `Cascade` (by property type), `Valid`, auto-mapping markers, group sequences and providers, `mergeConstraints()` (private members kept apart) | `Mapping/*.php`, `Constraints/Traverse.php`, `Constraints/Cascade.php`, `Constraints/DisableAutoMapping.php`, `Constraints/EnableAutoMapping.php` | ClassMetadataTest (29), MemberMetadataTest (8), PropertyMetadataTest (8 of 9), GetterMetadataTest (6) |
| `mapping::serialization`: `serialize()` and `unserialize()` of a constraint, member and class metadata (upstream's `__serialize()`/`__unserialize()`): PHP's bytes, objects met twice written once (`r:N;`), a closure refused with PHP's `Exception`; a constraint is rebuilt by its constructor from its serialized properties (those that are parameters), and the rebuilt one must serialize to the same bytes, else it is an error; `copy_class_metadata()` | `Constraint.php`, `Mapping/{Generic,Member,Class}Metadata.php` | ConstraintTest (3), MemberMetadataTest (3), ClassMetadataTest (1); the metadata of 137 fixture classes from `AttributeLoader`, byte for byte against recorded `serialize()` strings (`tests/mapping/serialization_test.rs`, `scripts/record.sh validator-serialize`) |
| `LazyLoadingMetadataFactory`: parent and interface constraints merged, parents' auto-mapping strategies seen by loaders; a PSR-6 pool (`with_cache()`, any psr-cache pool through `MetadataCache`) keeps the metadata before the parents' constraints are merged in, as a `ClassMetadataObject` (upstream's `__serialize()` properties; `ArrayAdapter`'s deep copy is `unserialize(serialize())`); `BlackHoleMetadataFactory` | `Mapping/Factory/*.php` | LazyLoadingMetadataFactoryTest (11), BlackHoleMetadataFactoryTest (2) |
| `LoaderChain`, `StaticMethodLoader` (static method bodies registered by the program) | `Mapping/Loader/LoaderInterface.php`, `LoaderChain.php`, `StaticMethodLoader.php` | LoaderChainTest (3), StaticMethodLoaderTest (7) |
| `AttributeLoader` (class, property and method attributes; `GroupSequence`, `GroupSequenceProvider`, constraints; `Callback` on a method; getters `get*`/`is*`/`has*`; `mappedClasses` from `#[ExtendsValidationFor]`, the target's own attributes first). Attributes are data (`php::attribute`) that the program declares; `constraints::arguments` builds `new $class(...$arguments)` as PHP binds arguments, for the built-in constraints that have a factory (`constraints::factories`) and the ones the program registers | `Mapping/Loader/AttributeLoader.php`, `Attribute/ExtendsValidationFor.php`, `Constraints/GroupSequenceProvider.php` | AttributeLoaderTest (14); the constraints' attribute tests: CascadeTest (2), ChoiceTest (1), CountTest (1), CountryTest (1), CurrencyTest (1), DateTest (1), DisableAutoMappingTest (1), DivisibleByTest (1), EnableAutoMappingTest (1), EqualToTest (1), GreaterThanOrEqualTest (1), GreaterThanTest (1), GroupSequenceProviderTest (1), HostnameTest (1), IsbnTest (1), IsinTest (1), IssnTest (1), JsonTest (1), LessThanOrEqualTest (1), LessThanTest (1), LocaleTest (1), LuhnTest (1), NegativeOrZeroTest (1), NegativeTest (1), NotBlankTest (2), NotEqualToTest (1), PositiveOrZeroTest (1), PositiveTest (1), TimeTest (1), TraverseTest (2), UniqueTest (1), ValidTest (3) |
| `RecursiveValidator`, `RecursiveContextualValidator`: values, objects, arrays and traversables; property and getter nodes; `Valid` cascading with groups; `Traverse` and `Cascade`; group sequences (also from a class, a provider or a group provider service); `validateProperty()`, `validatePropertyValue()` (with the existence check); `inContext()`, `atPath()`, object initializers; `normalizeGroups()` (`Groups::from_value`) | `Validator/*.php`, `ObjectInitializerInterface.php` | RecursiveValidatorTest (85 of 87, 2 n/a) |
| `ValidatorBuilder` (mappings, loaders, metadata factory, validator factory, translator and translation domain, object initializers, group provider locator, the existence check; the default translator is `TranslatorTrait` in `en`), `Validation` (`create_callable()`, `create_is_valid_callable()`, `create_validator()`, `create_validator_builder()`) | `ValidatorBuilder.php`, `Validation.php` | ValidatorBuilderTest (16), ValidationTest (4), ValidValidatorTest (2) |
| Feature `dependency-injection`: `AddConstraintValidatorsPass`, `AddValidatorInitializersPass`, `AttributeMetadataPass` (members and their attributes from the container's class registry), `AddAutoMappingConfigurationPass`; `ContainerConstraintValidatorFactory` (a PSR-11 container's services are values: a validator service is a `dependency_injection::ConstraintValidatorObject`); `dependency_injection::register_classes()` gives the passes' constructors and those of the validator services of a booted container (`dependency_injection::validator_services`: `Validation::createValidatorBuilder()` as a `ValidatorBuilderObject` whose method calls configure the builder, `getValidator()` as a `ValidatorObject`, `ContainerConstraintValidatorFactory` over a service locator, `EmailValidator`, and with feature `property-info` `PropertyInfoLoader`; `setTranslator()` with a service is refused: not ported; `setMappingCache()` keeps the pool service, and `getValidator()` on such a builder throws a `LogicException`: a container's pool service is not yet given to the builder's `set_mapping_cache()`) | `DependencyInjection/*.php`, `ContainerConstraintValidatorFactory.php` | AddConstraintValidatorsPassTest (3), AddValidatorInitializersPassTest (1), AttributeMetadataPassTest (9), AddAutoMappingConfigurationPassTest (4), ContainerConstraintValidatorFactoryTest (4) |
| Feature `property-info`: `PropertyInfoLoader` (auto-mapping: `Type`, `NotNull` and `All` constraints from symfony-property-info's list, type and access extractors; the class's or a property's `EnableAutoMapping`/`DisableAutoMapping`, else the `classValidatorRegexp`). PHP sets `$allConstraint->constraints`; here the metadata gets a new `All` in place of the old one (`ClassMetadata::replace_constraint`) | `Mapping/Loader/PropertyInfoLoader.php`, `AutoMappingTrait.php` | PropertyInfoLoaderTest (4) |
| `TraceableValidator` (forwards every call; records each `validate()` call's caller, value, constraints, groups and violations unless `disabled` returns true; `reset()`). The caller is the first code outside the validators, found with `#[track_caller]` on `ValidatorInterface::validate()` in place of `debug_backtrace()`: its file is the Rust source path | `Validator/TraceableValidator.php` | TraceableValidatorTest (2) |
| Feature `http-kernel`: the validator as http-kernel's `PayloadValidator` (`PayloadValidatorAdapter`, `ViolationList`, `all()` for `new Assert\All()`, `validation_failed()` for `ValidationFailedException`) | none (glue for `RequestPayloadValueResolver.php`) | symfony-http-kernel's RequestPayloadValueResolverTest and UploadedFileValueResolverTest |
| Feature `data-collector`: `ValidatorDataCollector` (the traced calls cloned with symfony-var-dumper on `lateCollect()`, the violation count, `reset()`; the `\Exception` caster drops `previous` and `trace`; the `FormInterface` caster calls the form object's `getName()`, `getData()` and `getConfig()->getType()->getInnerType()` by name, and throws PHP's "Call to undefined method" when the object has no such method) | `DataCollector/ValidatorDataCollector.php` | ValidatorDataCollectorTest (2) |
| Feature `console`: `DebugCommand` (`debug:validator` for a class the program declared, or for the `*.php` files of a directory found with symfony-finder and named by upstream's `namespace`/`class` patterns; options dumped by symfony-console's `Dumper` with symfony-var-dumper; `--show-all`) | `Command/DebugCommand.php` | DebugCommandTest (3) |
| Feature `console`: the validator as symfony-console's `InputValidator` for `#[MapInput]` (`InputValidatorAdapter`: the violation list and each violation's property path and message) | none (glue for console's `MapInputValueResolver.php`) | symfony-console's MapInputValueResolverTest, symfony-framework-bundle's ConsoleArgumentResolverTest |
| The XLIFF translations in upstream's `Resources/translations` (read from the fetched upstream tree; valid for symfony-translation's `XliffUtils::validateSchema()`, Norwegian alias, placeholders) | `Resources/translations/*.xlf` | TranslationFilesTest (4) |
| `PropertyPath::append()` | `Util/PropertyPath.php` | PropertyPathTest (1) |
| The exception classes and their `instanceof` tests | `Exception/*.php` | used by the tests above |

Known differences:

- Constraints are Rust structs (implementing `Constraint` and
  `PhpObject`) built from an options struct with upstream's named
  arguments; the `$options` array that upstream refuses cannot be passed.
- A validator gets the context with each call (`validateInContext()`);
  `initialize()` is gone (deprecated upstream).
- The test case sets the default locale to `en` (php-intl's
  `Locale::setDefault()`) and puts it back on drop, as upstream's
  `setUp()`/`tearDown()`; it does not set the default time zone yet.
- Classes are looked up in the class table of symfony-type-info, where
  the program declares them (PHP's reflection). The tests declare the
  fixtures as PHP reflects them (`scripts/record.sh validator-fixtures`).
- `StaticMethodLoader` calls a body that the program registered for the
  static method; a method without one is abstract.
- Rust has no attributes to reflect, so the program declares each class's
  attributes (`php::attribute::declare`) with the constructor arguments
  as written; a `new X(...)` in them is built when the attribute is. The
  tests declare the fixtures' attributes as PHP recorded them
  (`oracle/recorders/lib/attributes.php`, checked against
  `ReflectionAttribute`). `new $class(...)` knows only the constraint
  classes with a factory (every constraint this crate ports) and the
  program's own (`constraints::arguments::register`). A callable
  argument is a name or a `[class, method]` array (a normalizer only
  `'trim'`, `Unique`'s only `'intval'`); `When` takes an expression
  string, not a closure. PHP's binding errors are kept, without the file and line PHP
  adds to some of them.
- `resources/schema/validation.schema.json` is upstream's
  `Mapping/Loader/schema/validation.schema.json`;
  `YamlFileLoaderTest::testSchemaAcceptsTheFilesTheLoaderAccepts` checks
  it with the opis/json-schema port (php2rust/opis--json-schema-rs, a
  dev-dependency). The mapping files of the loader tests are copies in
  `tests/data/mapping/`.
- `ValidatorBuilder::set_mapping_cache()` takes any psr-cache pool. The
  XML and YAML mapping methods need the features `xml` and `yaml`. The callables of `Validation` are Rust closures; the by-ref
  `$violations` is an `Option<&mut ConstraintViolationList>`.
- `getPropertyValue()` cannot tell an `unset()` typed property from one
  never initialized, so a `__get()` fallback is not called for it
  (`testGetPropertyValueFromUninitializedPropertyShouldNotReturnNullIfMagicGetIsPresent`
  is pending).
- The factory shares each class's metadata (`SharedClassMetadata`), as PHP
  shares the object.
- The validator's `$groups` argument is typed (`Option<Groups>`); a PHP
  value goes through `Groups::from_value()`, which throws as
  `normalizeGroups()` does.
- php-value has no static properties: a static property's value is kept
  per thread in symfony-type-info's class table
  (`class_table::set_static_property()`), and `getPropertyValue()` reads
  it there, else the declared default.
- `Length` knows the charsets UTF-8 (`utf8`), ASCII, ISO-8859-1,
  ISO-8859-15, Windows-1252 and Windows-1250; another name is treated
  as an encoding mbstring does not know (the charset violation).
- A composite constraint takes its nested values as `Nested` (a
  constraint or another PHP value, which it refuses as upstream does).
- `PRETTY_DATE` writes a date as ICU 72 and later do for the `en` locale
  (`Mar 10, 2014, 12:00\u{202F}AM`, MEDIUM date and SHORT time in UTC);
  this port has no ICU date formatter, so other default locales are not
  followed.
- Dates are php-date's `DateTime`/`DateTimeImmutable`; `Range` refuses a
  date object of another implementation, and a date text php-date does
  not read is an error, never "not a date".
- `DivisibleBy` compares `sprintf('%.12e')` forms only with each other,
  so they are Rust's `{:.12e}`; `round()` is `f64::round`.
- `Email`'s `strict` mode uses php2rust's egulias/email-validator port
  with feature `email-strict`; without the feature, validating in that
  mode is an error. The validator does not write the
  default mode back into the constraint (`$constraint->mode`).
- `Type`'s `callable` refuses a string or an array (a function or method
  name only PHP's function table knows).
- AtLeastOneOfValidatorTest::testContextIsPropagatedToNestedConstraints
  waits for the `Expression` constraint.
- `DateTime` reads the value as UTF-8 (invalid bytes become U+FFFD);
  php-date refuses zone abbreviations other than `UTC`, `GMT`, `UCT` and
  `Z` with an `Unsupported` error.
