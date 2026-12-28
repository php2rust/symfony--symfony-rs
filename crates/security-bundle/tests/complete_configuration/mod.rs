//! `CompleteConfigurationTestCase` and its YAML and PHP loaders.
//!
//! The PHP fixtures cannot run: each `Fixtures/php` file is registered on
//! the `PhpFileLoader` as the configs PHP recorded it gives the security
//! extension (`passes_recorded::fixture`).
//!
//! Upstream: none

mod complete_configuration_test_case;
mod php_complete_configuration_test;
mod yaml_complete_configuration_test;

use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::FileLocator;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::kernel::bundle_interface::BundleInterface;
use symfony_dependency_injection::loader::{
    PhpFile, PhpFileLoader, Returned, YamlFileLoader, lock, shared,
};
use symfony_dependency_injection::{
    ClassMetadata, ContainerBuilder, Definition, Error, Reference, Result,
};
use php2rs_rustfony_security_bundle::dependency_injection::security::access_token::oidc_token_handler_factory::{
    HTTP_CLIENT_INTERFACE, JOSE_ALGORITHM, OIDC_TOKEN_GENERATE_COMMAND,
};
use php2rs_rustfony_security_bundle::dependency_injection::security::access_token::oidc_user_info_token_handler_factory::CACHE_INTERFACE;
use php2rs_rustfony_security_bundle::SecurityBundle;
use php2rs_rustfony_security_bundle::dependency_injection::security_extension::SecurityExtension;

/// The `Fixtures` directory of the upstream test.
const FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/security-bundle/Tests/DependencyInjection/Fixtures"
);

/// `getLoader()` and `getFileExtension()` of the concrete test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loader {
    Php,
    Yaml,
}

impl Loader {
    /// `getFileExtension()`.
    pub const fn file_extension(self) -> &'static str {
        match self {
            Self::Php => "php",
            Self::Yaml => "yml",
        }
    }

    /// `getContainer($file)`.
    pub fn get_container(self, file: &str) -> ContainerBuilder {
        self.try_get_container(file)
            .unwrap_or_else(|e| panic!("{file}: {}: {}", e.class(), e.message()))
    }

    /// `getContainer($file)`, or what it throws.
    pub fn try_get_container(self, file: &str) -> Result<ContainerBuilder> {
        let file = format!("{file}.{}", self.file_extension());

        let mut container = crate::passes_recorded::container();
        // The test's dev dependencies: web-token/jwt-library, the HTTP
        // client, a PSR-6 cache and the OIDC token generation command.
        let mut classes = (*container.class_registry()).clone();
        classes
            .add_class(ClassMetadata::interface(JOSE_ALGORITHM))
            .add_class(ClassMetadata::interface(HTTP_CLIENT_INTERFACE))
            .add_class(ClassMetadata::interface(CACHE_INTERFACE))
            .add_class(ClassMetadata::class(OIDC_TOKEN_GENERATE_COMMAND));
        container.set_class_registry(Arc::new(classes));
        container.set_parameter("kernel.debug", false)?;
        container.set_parameter("request_listener.http_port", 80)?;
        container.set_parameter("request_listener.https_port", 443)?;
        container.register("cache.app", Some("stdClass"))?;

        let security = Arc::new(SecurityExtension::new());
        container.register_extension(Arc::clone(&security) as _);

        // Attach all default factories
        SecurityBundle::add_factories(&security);
        SecurityBundle::new().build(&mut container)?;
        let mut container = self.load(container, &file)?;

        let config = container.get_compiler_pass_config();
        config.set_removing_passes(Vec::new());
        config.set_after_removing_passes(Vec::new());
        container.compile(false)?;

        Ok(container)
    }

    /// `$this->getLoader($container)->load($file)`.
    fn load(self, container: ContainerBuilder, file: &str) -> Result<ContainerBuilder> {
        let shared = shared(container);
        let dir = format!("{FIXTURES}/{}", self.file_extension());
        let locator = Arc::new(FileLocator::new([dir.clone()]));
        let loader: Arc<dyn LoaderInterface> = match self {
            Self::Php => {
                let loader = PhpFileLoader::new(shared.clone(), locator, None, false);
                for name in crate::passes_recorded::fixture_names() {
                    let configs = crate::passes_recorded::fixture(&name).expect("fixture");
                    loader.register(
                        &format!("{dir}/{name}.php"),
                        PhpFile::new(move |scope| {
                            let mut container = lock(scope.container);
                            for config in configs.values() {
                                container
                                    .load_from_extension("security", config.as_array().cloned())?;
                            }
                            Ok(Returned::Nothing)
                        }),
                    );
                }
                loader
            }
            Self::Yaml => YamlFileLoader::new(shared.clone(), locator, None, false),
        };
        let result = loader.load(&Value::from(file), None);
        drop(loader);
        let container = Arc::try_unwrap(shared)
            .map_err(|_| Error::logic("the loader kept the container"))?
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        result.map_err(|e| symfony_dependency_injection::loader::from_config_error(&e))?;
        Ok(container)
    }
}

/// A value as `assertEquals()` compares it: definitions as their parent,
/// class, factory and arguments, references as `@id`, iterator arguments
/// as their values, arrays by their pairs in any order.
pub fn norm(value: &Value) -> Value {
    if let Some(definition) = Definition::from_value(value) {
        return Value::Array(php_array![
            "parent" => definition.parent().map_or(Value::Null, Value::from),
            "class" => definition.class().map_or(Value::Null, Value::from),
            "factory" => norm(&definition.factory()),
            "arguments" => norm(&Value::Array(definition.arguments())),
        ]);
    }
    if let Some(reference) = Reference::from_value(value) {
        return Value::from(format!("@{}", reference.id()));
    }
    if let Some(iterator) = IteratorArgument::from_value(value) {
        return Value::Array(php_array!["iterator" => norm(&Value::Array(iterator.values()))]);
    }
    match value {
        Value::Array(array) => {
            let mut pairs: Vec<(Key, Value)> = array
                .iter()
                .map(|(key, value)| (key.clone(), norm(value)))
                .collect();
            pairs.sort_by_key(|(key, _)| key.bytes().into_owned());
            let mut out = PhpArray::new();
            for (key, value) in pairs {
                out.insert(key, value);
            }
            Value::Array(out)
        }
        value => value.clone(),
    }
}

/// `assertEquals($expected, $actual)`: arrays by their pairs, scalars as
/// PHPUnit's `ScalarComparator` compares them (as strings when one is a
/// string, else with PHP's `==`).
#[track_caller]
pub fn assert_equals(expected: impl Into<Value>, actual: &Value) {
    let (expected, actual) = (norm(&expected.into()), norm(actual));
    assert!(
        equals(&expected, &actual),
        "assertEquals failed\nexpected: {expected:?}\n  actual: {actual:?}"
    );
}

fn equals(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, value)| b.get(key).is_some_and(|other| equals(value, other)))
        }
        (Value::Array(_), _) | (_, Value::Array(_)) => false,
        (Value::String(_), Value::Null | Value::String(_) | Value::Int(_))
        | (Value::Null | Value::Int(_), Value::String(_)) => {
            expected.to_php_string() == actual.to_php_string()
                || (expected.is_null() && actual.to_php_string().is_some_and(|s| s.is_empty()))
                || (actual.is_null() && expected.to_php_string().is_some_and(|s| s.is_empty()))
        }
        (Value::Null, Value::Bool(b)) | (Value::Bool(b), Value::Null) => !b,
        (Value::Int(i), Value::Bool(b)) | (Value::Bool(b), Value::Int(i)) => (*i != 0) == *b,
        (Value::Null, Value::Int(i)) | (Value::Int(i), Value::Null) => *i == 0,
        _ => expected == actual,
    }
}

/// `(string) $reference`.
pub fn reference_id(value: &Value) -> String {
    Reference::from_value(value)
        .unwrap_or_else(|| panic!("not a reference: {value:?}"))
        .id()
        .to_owned()
}

/// `$array[$key]`.
pub fn at(value: &Value, key: impl Into<Key>) -> Value {
    value
        .as_array()
        .unwrap_or_else(|| panic!("not an array: {value:?}"))
        .get(&key.into())
        .cloned()
        .unwrap_or_else(|| panic!("no such key in {value:?}"))
}
