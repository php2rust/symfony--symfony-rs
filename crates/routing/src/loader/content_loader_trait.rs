//! Port of Symfony\Component\Routing\Loader\ContentLoaderTrait.php: the
//! routes and imports of a configuration array (a YAML file, or the
//! array a PHP file returns).
//!
//! The trait's methods are functions on the file loader that uses it
//! (its `import()`, `setCurrentDir()` and `$env`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/ContentLoaderTrait.php

use php_value::{Key, PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::loader::FileLoader;

use super::configurator::traits::localized_route_trait::new_route;
use super::configurator::traits::{
    add_host, add_prefix, bytes_of, create_localized_route, key_of, track_glob_resource,
};
use super::{cfg, collection_argument, invalid_argument, type_error};
use crate::route_collection::RouteCollection;

const AVAILABLE_KEYS: [&str; 19] = [
    "resource",
    "type",
    "prefix",
    "path",
    "host",
    "schemes",
    "methods",
    "defaults",
    "requirements",
    "options",
    "condition",
    "controller",
    "name_prefix",
    "trailing_slash_on_root",
    "locale",
    "format",
    "utf8",
    "exclude",
    "stateless",
];

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `isset($config[$key])`.
fn isset(config: &PhpArray, key: &str) -> bool {
    get(config, key).is_some()
}

/// `$config[$key] ?? null`.
fn get<'a>(config: &'a PhpArray, key: &str) -> Option<&'a Value> {
    config.get(&Key::from(key)).filter(|v| !v.is_null())
}

/// `$config[$key] ?? []` passed to an `array` parameter.
fn array_or_empty(
    config: &PhpArray,
    key: &str,
    method: &str,
    parameter: &str,
) -> Result<PhpArray, ConfigError> {
    match get(config, key) {
        None => Ok(PhpArray::new()),
        Some(Value::Array(array)) => Ok(array.clone()),
        Some(other) => Err(type_error(format!(
            "Symfony\\Component\\Routing\\RouteCollection::{method}(): Argument #1 (${parameter}) must be of type array, {} given",
            other.debug_type()
        ))),
    }
}

/// `string|array` of `setSchemes()` and `setMethods()`.
fn names(value: &Value) -> Vec<String> {
    let list = match value {
        Value::Array(array) => array.values().map(bytes_of).collect(),
        other => vec![bytes_of(other)],
    };
    list.into_iter().map(|b| lossy(&b)).collect()
}

/// The file loader the trait is used by.
pub struct ContentLoader<'a> {
    /// `$this`.
    pub file_loader: &'a FileLoader,
    /// `$this::class`.
    pub class: &'a str,
}

impl ContentLoader<'_> {
    /// `loadContent($collection, $config, $path, $file)`.
    ///
    /// # Errors
    ///
    /// An invalid definition, or an import that fails.
    pub fn load_content(
        &self,
        collection: &mut RouteCollection,
        config: &PhpArray,
        path: &[u8],
        file: &Value,
    ) -> Result<(), ConfigError> {
        let env = self
            .file_loader
            .loader()
            .env()
            .filter(|e| !e.is_empty() && *e != b"0");
        for (name, entry) in config.iter() {
            let name = key_of(name);
            let mut when = name.clone();
            let entries: PhpArray = if name.starts_with(b"when@") {
                let Some(env) = env else { continue };
                if [b"when@", env].concat() != name {
                    continue;
                }
                when.extend_from_slice(b"\" when \"@");
                when.extend_from_slice(env);
                match entry {
                    Value::Array(entries) => entries.clone(),
                    _ => PhpArray::new(),
                }
            } else {
                let mut entries = PhpArray::new();
                entries.insert(Key::from_bytes(&name), entry.clone());
                entries
            };

            for (name, config) in entries.iter() {
                Self::validate(config, &when, path)?;
                let Value::Array(config) = config else {
                    continue;
                };
                if isset(config, "resource") {
                    self.parse_import(collection, config, path, file)?;
                } else {
                    Self::parse_route(collection, &key_of(name), config, path)?;
                }
            }
        }
        Ok(())
    }

    /// `parseRoute($collection, $name, $config, $path)`: a route or an
    /// alias.
    ///
    /// # Errors
    ///
    /// A requirement without a placeholder name, or a value Route
    /// refuses.
    pub fn parse_route(
        collection: &mut RouteCollection,
        name: &[u8],
        config: &PhpArray,
        path: &[u8],
    ) -> Result<(), ConfigError> {
        if let Some(alias) = get(config, "alias") {
            let alias = collection.add_alias(name, &bytes_of(alias)).map_err(cfg)?;
            if let Some(deprecation) = get(config, "deprecated") {
                let field = |key: &str| match deprecation {
                    Value::Array(d) => get(d, key).map_or_else(Vec::new, bytes_of),
                    _ => Vec::new(),
                };
                alias
                    .set_deprecated(field("package"), field("version"), field("message"))
                    .map_err(cfg)?;
            }
            return Ok(());
        }

        let mut defaults = array_or_empty(config, "defaults", "addDefaults", "defaults")?;
        let requirements =
            array_or_empty(config, "requirements", "addRequirements", "requirements")?;
        let mut options = array_or_empty(config, "options", "addOptions", "options")?;

        for (placeholder, requirement) in requirements.iter() {
            if let Key::Int(placeholder) = placeholder {
                return Err(invalid_argument(format!(
                    "A placeholder name must be a string ({placeholder} given). Did you forget to specify the placeholder key for the requirement \"{}\" of route \"{}\" in \"{}\"?",
                    lossy(&bytes_of(requirement)),
                    lossy(name),
                    lossy(path)
                )));
            }
        }

        Self::special_keys(config, &mut defaults, &mut options);

        let route_path = config.get(&Key::from("path")).cloned().unwrap_or_default();
        let (mut routes, _) = create_localized_route(
            &mut RouteCollection::new(),
            name,
            &route_path,
            b"",
            None,
            &new_route,
        )?;
        routes.add_defaults(&defaults).map_err(cfg)?;
        routes.add_requirements(&requirements).map_err(cfg)?;
        routes.add_options(&options);
        let schemes = get(config, "schemes").map_or_else(Vec::new, names);
        routes.set_schemes(&schemes.iter().map(String::as_str).collect::<Vec<_>>());
        let methods = get(config, "methods").map_or_else(Vec::new, names);
        routes.set_methods(&methods.iter().map(String::as_str).collect::<Vec<_>>());
        routes.set_condition(&get(config, "condition").map_or_else(Vec::new, bytes_of));

        if let Some(host) = get(config, "host") {
            add_host(&mut routes, host)?;
        }

        collection.add_collection(routes);
        Ok(())
    }

    /// The `controller`, `locale`, `format`, `utf8` and `stateless` keys,
    /// as defaults and options.
    fn special_keys(config: &PhpArray, defaults: &mut PhpArray, options: &mut PhpArray) {
        for (key, default) in [
            ("controller", "_controller"),
            ("locale", "_locale"),
            ("format", "_format"),
        ] {
            if let Some(value) = get(config, key) {
                defaults.insert(default, value.clone());
            }
        }
        if let Some(utf8) = get(config, "utf8") {
            options.insert("utf8", utf8.clone());
        }
        if let Some(stateless) = get(config, "stateless") {
            defaults.insert("_stateless", stateless.clone());
        }
    }

    /// `parseImport($collection, $config, $path, $file)`: imports the
    /// resource and applies the import's settings to its routes.
    ///
    /// # Errors
    ///
    /// The import fails, or a setting Route refuses.
    pub fn parse_import(
        &self,
        collection: &mut RouteCollection,
        config: &PhpArray,
        path: &[u8],
        file: &Value,
    ) -> Result<(), ConfigError> {
        let r#type = get(config, "type").map(bytes_of);
        let prefix = get(config, "prefix")
            .cloned()
            .unwrap_or_else(|| Value::from(""));
        let mut defaults = array_or_empty(config, "defaults", "addDefaults", "defaults")?;
        let requirements =
            array_or_empty(config, "requirements", "addRequirements", "requirements")?;
        let mut options = array_or_empty(config, "options", "addOptions", "options")?;
        let host = get(config, "host");
        let condition = get(config, "condition");
        let schemes = get(config, "schemes");
        let methods = get(config, "methods");
        let trailing_slash_on_root =
            get(config, "trailing_slash_on_root").is_none_or(Value::is_truthy);
        let name_prefix = get(config, "name_prefix");
        let exclude = get(config, "exclude").cloned().unwrap_or_default();

        Self::special_keys(config, &mut defaults, &mut options);

        self.file_loader
            .set_current_dir(&php_value::path::dirname(path));
        let resource = config
            .get(&Key::from("resource"))
            .cloned()
            .unwrap_or_default();
        track_glob_resource(self.file_loader, &resource, collection)?;
        let source = match file {
            Value::Null => None,
            other => Some(bytes_of(other)),
        };
        let imported = self.file_loader.import(
            &resource,
            r#type.as_deref(),
            false,
            source.as_deref(),
            &exclude,
        )?;
        let imported: Vec<Value> = match imported {
            Value::Array(list) => list.values().cloned().collect(),
            other if !other.is_truthy() => Vec::new(),
            other => vec![other],
        };

        for sub_collection in imported {
            let sub_collection = collection_argument(
                &sub_collection,
                &format!("{}::addPrefix", self.class),
                1,
                "routes",
            )?;
            let routes = {
                let mut sub = sub_collection.lock();
                add_prefix(&mut sub, &prefix, trailing_slash_on_root)?;
                if let Some(host) = host {
                    add_host(&mut sub, host)?;
                }
                if let Some(condition) = condition {
                    sub.set_condition(&bytes_of(condition));
                }
                if let Some(schemes) = schemes {
                    let schemes = names(schemes);
                    sub.set_schemes(&schemes.iter().map(String::as_str).collect::<Vec<_>>());
                }
                if let Some(methods) = methods {
                    let methods = names(methods);
                    sub.set_methods(&methods.iter().map(String::as_str).collect::<Vec<_>>());
                }
                if let Some(name_prefix) = name_prefix {
                    sub.add_name_prefix(&bytes_of(name_prefix)).map_err(cfg)?;
                }
                sub.add_defaults(&defaults).map_err(cfg)?;
                sub.add_requirements(&requirements).map_err(cfg)?;
                sub.add_options(&options);
                sub.clone()
            };
            collection.add_collection(routes);
        }
        Ok(())
    }

    /// `validate($config, $name, $path)`.
    ///
    /// # Errors
    ///
    /// The definition is not an array, or has keys that do not go
    /// together.
    pub fn validate(config: &Value, name: &[u8], path: &[u8]) -> Result<(), ConfigError> {
        let (name, path) = (lossy(name), lossy(path));
        let Value::Array(config) = config else {
            return Err(invalid_argument(format!(
                "The definition of \"{name}\" in \"{path}\" must be an array."
            )));
        };
        if isset(config, "alias") {
            return Self::validate_alias(config, &name, &path);
        }
        let extra_keys: Vec<String> = config
            .keys()
            .map(|k| lossy(&key_of(k)))
            .filter(|k| !AVAILABLE_KEYS.contains(&k.as_str()))
            .collect();
        if !extra_keys.is_empty() {
            return Err(invalid_argument(format!(
                "The routing file \"{path}\" contains unsupported keys for \"{name}\": \"{}\". Expected one of: \"{}\".",
                extra_keys.join("\", \""),
                AVAILABLE_KEYS.join("\", \"")
            )));
        }
        if isset(config, "resource") && isset(config, "path") {
            return Err(invalid_argument(format!(
                "The routing file \"{path}\" must not specify both the \"resource\" key and the \"path\" key for \"{name}\". Choose between an import and a route definition."
            )));
        }
        if !isset(config, "resource") && isset(config, "type") {
            return Err(invalid_argument(format!(
                "The \"type\" key for the route definition \"{name}\" in \"{path}\" is unsupported. It is only available for imports in combination with the \"resource\" key."
            )));
        }
        if !isset(config, "resource") && !isset(config, "path") {
            return Err(invalid_argument(format!(
                "You must define a \"path\" for the route \"{name}\" in file \"{path}\"."
            )));
        }
        let in_defaults =
            |key: &str| matches!(get(config, "defaults"), Some(Value::Array(d)) if isset(d, key));
        if isset(config, "controller") && in_defaults("_controller") {
            return Err(invalid_argument(format!(
                "The routing file \"{path}\" must not specify both the \"controller\" key and the defaults key \"_controller\" for \"{name}\"."
            )));
        }
        if isset(config, "stateless") && in_defaults("_stateless") {
            return Err(invalid_argument(format!(
                "The routing file \"{path}\" must not specify both the \"stateless\" key and the defaults key \"_stateless\" for \"{name}\"."
            )));
        }
        Ok(())
    }

    /// `validateAlias($config, $name, $path)`.
    fn validate_alias(config: &PhpArray, name: &str, path: &str) -> Result<(), ConfigError> {
        for (key, value) in config.iter() {
            let key = key_of(key);
            if key != b"alias" && key != b"deprecated" {
                return Err(invalid_argument(format!(
                    "The routing file \"{path}\" must not specify other keys than \"alias\" and \"deprecated\" for \"{name}\"."
                )));
            }
            if key == b"deprecated" {
                let has = |field: &str| matches!(value, Value::Array(v) if isset(v, field));
                if !has("package") {
                    return Err(invalid_argument(format!(
                        "The routing file \"{path}\" must specify the attribute \"package\" of the \"deprecated\" option for \"{name}\"."
                    )));
                }
                if !has("version") {
                    return Err(invalid_argument(format!(
                        "The routing file \"{path}\" must specify the attribute \"version\" of the \"deprecated\" option for \"{name}\"."
                    )));
                }
            }
        }
        Ok(())
    }
}
