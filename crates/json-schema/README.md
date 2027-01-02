<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony JsonSchema

Private workspace crate: a port of `symfony/json-schema` v8.2.3
(`b8954aaf`). MIT; Symfony source and tests copyright Fabien Potencier. No
PHP source code is used. Unofficial, not affiliated with or endorsed by
Symfony or PHP.

```rust
use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_json_schema::{
    Configuration, GeneratorOptions, SchemaGenerator, SchemaGeneratorInterface,
};
use symfony_type_info::Type;

let generator = SchemaGenerator::create(GeneratorOptions::default());
let ty = Type::nullable(Type::int()).unwrap();
let schema = generator.generate(&ty, &Configuration::default(), None).unwrap();
let expected = php_array!["type" => php_array!["integer", "null"]];
assert!(schema.get_root().identical(&expected.into()));
```

The classes to describe, their doc comments, `use` statements and
`#[JsonSchemaConstraint]` attributes come from the class table of
[`php2rs-rustfony-type-info`](../type-info/README.md); the cases of enums come from
the registry of `php2rs-class-runtime`, and the attributes of the serializer
and the validator from the registries of those crates.

| Contract | Source | Evidence |
|---|---|---|
| `SchemaGenerator`: builtin types, unions, intersections, collections, array and object shapes, classes with their properties (access, defaults, descriptions, required), generic classes with their template values, recursion, the parameters of a function | `SchemaGenerator.php`, `SchemaGeneratorInterface.php` | SchemaGeneratorTest, GenericSchemaGeneratorTest (1 `n/a`) |
| `Configuration`, `Direction`, `DefinitionParent` | `Configuration.php`, `Direction.php`, `DefinitionParent.php` | ConfigurationTest (1 `n/a`) |
| `Dialect` (JSON Schema 2020-12, OpenAPI 3.0 and 3.1), `NullSyntax`, `DialectKeywords` | `Dialect.php`, `NullSyntax.php`, `DialectKeywords.php` | DialectTest, DialectKeywordsTest |
| `Schema` (`flatten()`, empty schemas as JSON objects), `SchemaDocument` (shared definitions, rolled back after a failure) | `Schema.php`, `SchemaDocument.php` | SchemaTest, SchemaDocumentTest |
| `ShortNameDefinitionPolicy` and the policies, processors, resolvers, providers and enrichers of an application | `DefinitionPolicy/*.php`, `DefinitionProcessor/*.php`, `ClassSchemaResolver/*.php`, `PropertySchemaProvider/*.php`, `PropertySchemaEnricher/*.php` | ShortNameDefinitionPolicyTest, SchemaGeneratorTest |
| `NativeClassSchemaResolver`: dates, uids, numbers and backed enums, in the format of the serializer's context | `ClassSchemaResolver/NativeClassSchemaResolver.php` | NativeClassSchemaResolverTest |
| `#[JsonSchemaConstraint]` and its enricher | `Attribute/JsonSchemaConstraint.php`, `PropertySchemaEnricher/AttributePropertySchemaEnricher.php` | SchemaGeneratorTest |
| Names, paths, groups and discriminator maps of the serializer (feature `serializer`) | `SchemaGenerator.php` | SchemaGeneratorTest |
| The keywords of the validator's constraints, with validation groups and sequences (feature `validator`) | `PropertySchemaEnricher/ValidatorPropertySchemaEnricher.php` | SchemaGeneratorTest |
| `JsonSchemaBundle` with its `Resources/config/json_schema.php` (feature `dependency-injection`, module `bundle`): the generator and its tagged extensions; `SerializerDefaultContextPass` | `JsonSchemaBundle.php`, `DependencyInjection/SerializerDefaultContextPass.php` | JsonSchemaBundleTest |

## Differences from PHP

- A `Parameter` holds what PHP reads from the source code of a function:
  its doc comment (from the class table for a method) and its
  `#[JsonSchemaConstraint]` attributes are given by the caller.
- An enum without declared cases gives a `LogicException`.
- The types of an attribute's arguments are checked without PHP's weak
  mode conversions.

The test fixture classes are recorded from PHP
(`scripts/record.sh json-schema-fixtures`); the expected schemas in
`tests/schemas` are upstream's.
