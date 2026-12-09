# Symfony PropertyInfo (partial)

Private workspace crate: a partial port of `symfony/property-info` v8.1.10
(`cb5bfc9f`), as installed by symfony/demo. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed by
Symfony.

This crate holds only what `symfony-property-access` needs. Types, property
lists, descriptions and the other extractors need `symfony/type-info`, which
is not ported. All 143 upstream tests are still pending.

| Contract | Source | Evidence |
|---|---|---|
| PropertyReadInfo and PropertyWriteInfo (types, names, visibility, static, by-reference, adder and remover pairs, constructor, errors) | `PropertyReadInfo.php`, `PropertyWriteInfo.php` | PropertyAccessorTest through symfony-property-access |
| PropertyReadInfoExtractorInterface, PropertyWriteInfoExtractorInterface | `PropertyReadInfoExtractorInterface.php`, `PropertyWriteInfoExtractorInterface.php` | as above |
| ReflectionExtractor `getReadInfo()` and `getWriteInfo()` with the accessor, mutator, adder and remover prefixes, magic methods, constructor promotion, hooks and asymmetric visibility; the error messages for a property that is not writable | `Extractor/ReflectionExtractor.php` (read and write info part only) | as above; ReflectionExtractorTest is pending |

Not ported yet: `getProperties()`, `getType()`, `isReadable()`,
`isWritable()`, `isInitializable()`, PropertyInfoExtractor, the PhpDoc,
PhpStan, Serializer and ConstructorExtractor extractors, and the
DependencyInjection pass.
