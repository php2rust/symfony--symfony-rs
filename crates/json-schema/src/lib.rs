//! Port of symfony/json-schema: generates the JSON Schema of the types of
//! an application, for JSON Schema 2020-12 and `OpenAPI` 3.0 and 3.1.
//!
//! A schema is a [`PhpArray`](php2rs_compatibility_tools::value::PhpArray). The classes, their
//! doc comments and their attributes come from the class table of
//! `symfony-type-info`; the cases of enums from the registry of
//! `symfony-php-classes`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

mod array;
pub mod attribute;
#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod class_schema_resolver;
mod configuration;
mod definition_parent;
pub mod definition_policy;
pub mod definition_processor;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
mod dialect;
mod dialect_keywords;
mod direction;
mod exception;
pub mod property_schema_enricher;
pub mod property_schema_provider;
mod schema;
mod schema_document;
mod schema_generator;

pub use configuration::{Configuration, Options, ValidationGroup};
pub use definition_parent::DefinitionParent;
pub use dialect::{Dialect, NullSyntax};
pub use dialect_keywords::DialectKeywords;
pub use direction::Direction;
pub use exception::{Error, Result};
pub use schema::Schema;
pub use schema_document::{Identity, SchemaDocument, class_name};
pub use schema_generator::{
    Extractor, GeneratorOptions, Parameter, SchemaGenerator, SchemaGeneratorInterface,
};
