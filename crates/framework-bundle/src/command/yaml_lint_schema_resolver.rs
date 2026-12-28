//! Port of Symfony\Bundle\FrameworkBundle\Command\YamlLintSchemaResolver.php:
//! resolves the default JSON Schema of a YAML file, based on Symfony
//! conventions.
//!
//! A schema declared by the document itself, through the decorated
//! resolver, comes first. `NONE` from the decorated resolver is returned
//! as is, so that the document is not validated. Then well-known config
//! files (routes, services, serializer and validator mappings) validate
//! against their component schema, wherever they live, since the naming
//! convention also applies inside bundles. Finally, the bundle
//! configuration files of this project (the packages directory of its
//! config directory) fall back to the generated schema.json when it
//! exists. Any other file has no schema.
//!
//! Without a config directory, the generated schema is never applied.
//!
//! The components' schemas are compiled in
//! ([`symfony_yaml::schema::embedded`]), under the paths they have in
//! `/vendor/symfony`: the four components are always installed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/YamlLintSchemaResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpString;
use php2rs_compatibility_tools::value::path::{realpath, to_path};
use symfony_yaml::schema::{SchemaResolverInterface, embedded};

/// `YamlLintSchemaResolver::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\YamlLintSchemaResolver";

/// A schema resolver that a container's services share.
pub type SharedSchemaResolver = Arc<dyn SchemaResolverInterface + Send + Sync>;

/// `final class YamlLintSchemaResolver implements SchemaResolverInterface`.
#[derive(Default)]
pub struct YamlLintSchemaResolver {
    config_dir: Option<PhpString>,
    schema_resolver: Option<SharedSchemaResolver>,
}

impl std::fmt::Debug for YamlLintSchemaResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("YamlLintSchemaResolver")
            .field("config_dir", &self.config_dir)
            .finish_non_exhaustive()
    }
}

impl YamlLintSchemaResolver {
    /// `new YamlLintSchemaResolver($configDir, $schemaResolver)`.
    pub fn new(config_dir: Option<&str>, schema_resolver: Option<SharedSchemaResolver>) -> Self {
        Self {
            // `if ($this->configDir && ...)`
            config_dir: config_dir
                .filter(|dir| !dir.is_empty() && *dir != "0")
                .map(PhpString::from),
            schema_resolver,
        }
    }
}

/// `$text ? $text : null`.
fn truthy(text: &[u8]) -> bool {
    !text.is_empty() && text != b"0"
}

/// `canonicalize($path)`.
fn canonicalize(path: &[u8]) -> Vec<u8> {
    let path = realpath(path).unwrap_or_else(|| path.to_vec());
    path.into_iter()
        .map(|b| if b == b'\\' { b'/' } else { b })
        .collect()
}

/// The part before a `.yml` or `.yaml` extension. The `$` of the patterns
/// also matches before a final line feed.
fn without_yaml_extension(file: &[u8]) -> Option<&[u8]> {
    let file = file.strip_suffix(b"\n").unwrap_or(file);
    file.strip_suffix(b".yaml")
        .or_else(|| file.strip_suffix(b".yml"))
}

/// The texts that follow each `(^|/)$directory` in `name`.
fn after<'a>(name: &'a [u8], directory: &'a [u8]) -> impl Iterator<Item = &'a [u8]> {
    (0..name.len())
        .filter(move |&i| name[i..].starts_with(directory) && (i == 0 || name[i - 1] == b'/'))
        .map(move |i| &name[i + directory.len()..])
}

/// `.+`: any characters but a line feed, at least one.
fn is_some_line(text: &[u8]) -> bool {
    !text.is_empty() && !text.contains(&b'\n')
}

/// `getComponentSchemas()`: the component schema of a well-known file.
fn component_schema(file: &[u8]) -> Option<PhpString> {
    let name = without_yaml_extension(file)?;

    // `#(^|/)config/routes(\.ya?ml|/.+\.ya?ml)$#`
    if after(name, b"config/routes")
        .any(|rest| rest.is_empty() || rest.strip_prefix(b"/").is_some_and(is_some_line))
    {
        return Some(embedded::embed(
            "/vendor/symfony/routing/Loader/schema/routing.schema.json",
            symfony_routing::loader::YAML_SCHEMA,
        ));
    }
    // `#(^|/)config/services(\.ya?ml|_[^/]+\.ya?ml)$#`
    if after(name, b"config/services").any(|rest| {
        rest.is_empty()
            || rest
                .strip_prefix(b"_")
                .is_some_and(|rest| !rest.is_empty() && !rest.contains(&b'/'))
    }) {
        return Some(embedded::embed(
            "/vendor/symfony/dependency-injection/Loader/schema/services.schema.json",
            symfony_dependency_injection::loader::YAML_SCHEMA,
        ));
    }
    // `#(^|/)config/serializer/.+\.ya?ml$#`
    if after(name, b"config/serializer/").any(is_some_line) {
        return Some(embedded::embed(
            "/vendor/symfony/serializer/Mapping/Loader/schema/serialization.schema.json",
            symfony_serializer::mapping::loader::YAML_SCHEMA,
        ));
    }
    // `#(^|/)config/validator/.+\.ya?ml$#`
    if after(name, b"config/validator/").any(is_some_line) {
        return Some(embedded::embed(
            "/vendor/symfony/validator/Mapping/Loader/schema/validation.schema.json",
            symfony_validator::mapping::loader::YAML_SCHEMA,
        ));
    }

    None
}

impl SchemaResolverInterface for YamlLintSchemaResolver {
    fn resolve(&self, content: &[u8], file: Option<&PhpString>) -> Option<PhpString> {
        if let Some(schema) = self
            .schema_resolver
            .as_ref()
            .and_then(|resolver| resolver.resolve(content, file))
            .filter(|schema| truthy(schema))
        {
            return Some(schema);
        }

        let file = canonicalize(file.filter(|file| truthy(file))?);
        if let Some(schema) = component_schema(&file) {
            return Some(schema);
        }

        let config_dir = self.config_dir.as_ref()?;
        without_yaml_extension(&file)?;
        let schema = PhpString::from([config_dir.as_bytes(), b"/schema.json"].concat());
        let packages = [canonicalize(config_dir), b"/packages/".to_vec()].concat();

        (to_path(&schema).is_some_and(|path| path.is_file()) && file.starts_with(&packages))
            .then_some(schema)
    }
}
