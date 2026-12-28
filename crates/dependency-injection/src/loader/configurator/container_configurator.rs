//! Port of ContainerConfigurator.php: the `$container` of a PHP
//! configuration file, and the functions the file declares (`service()`,
//! `param()`, `inline_service()`, `tagged_iterator()`, ...).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/ContainerConfigurator.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{
    EnvConfigurator, ExpressionConfigurator, InlineServiceConfigurator, ParamConfigurator,
    ParametersConfigurator, ReferenceConfigurator, ServicesConfigurator, process_value,
};
use crate::argument::{
    AbstractArgument, IteratorArgument, ServiceLocatorArgument, TaggedClassMapArgument,
};
use crate::definition::Definition;
use crate::exception::{Error, Result};
use crate::loader::{
    IgnoreErrors, PhpFileLoader, SharedContainer, UndefinedExtensionHandler, di, lock,
};

/// `ContainerConfigurator`.
#[derive(Clone)]
pub struct ContainerConfigurator {
    container: SharedContainer,
    loader: Arc<PhpFileLoader>,
    path: String,
    file: String,
    env: Option<String>,
    anonymous_count: Arc<Mutex<i64>>,
}

impl ContainerConfigurator {
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\ContainerConfigurator";
    pub const FACTORY: &'static str = "container";

    /// `new ContainerConfigurator($container, $loader, $instanceof,
    /// $path, $file, $env)`; `$instanceof` is the loader's.
    pub fn new(
        container: SharedContainer,
        loader: Arc<PhpFileLoader>,
        path: &str,
        file: &str,
        env: Option<&str>,
    ) -> Self {
        Self {
            container,
            loader,
            path: path.to_string(),
            file: file.to_string(),
            env: env.map(str::to_string),
            anonymous_count: Arc::new(Mutex::new(0)),
        }
    }

    /// The container that the services go to; a file reads its class
    /// registry where PHP code uses `class_exists()` or reflection.
    pub const fn container(&self) -> &SharedContainer {
        &self.container
    }

    /// `extension($namespace, $config, $prepend)`: `$config` is usually an
    /// array, but it can be any value the configuration tree accepts.
    pub fn extension(
        &self,
        namespace: &str,
        config: impl Into<Value>,
        prepend: bool,
    ) -> Result<()> {
        let config = match process_value(config.into(), false)? {
            Value::Null => Value::Array(PhpArray::new()),
            config => config,
        };
        let mut container = lock(&self.container);

        if prepend {
            container.prepend_extension_value(namespace, config);
            return Ok(());
        }

        if !container.has_extension(namespace) {
            let extensions: Vec<String> = container
                .get_extensions()
                .values()
                .map(|e| e.get_alias())
                .filter(|a| !a.is_empty() && a != "0")
                .collect();
            return Err(Error::invalid_argument(
                UndefinedExtensionHandler::get_error_message(
                    namespace,
                    Some(&self.file),
                    namespace,
                    &extensions,
                    &UndefinedExtensionHandler::get_packages(&container)?,
                ),
            ));
        }

        container.append_extension_value(namespace, config)
    }

    /// `import($resource, $type, $ignoreErrors, $exclude)`.
    pub fn import(
        &self,
        resource: &str,
        r#type: Option<&str>,
        ignore_errors: IgnoreErrors,
        exclude: &Value,
    ) -> Result<()> {
        let loader = self.loader.file_loader();
        loader.set_current_dir(&dirname(&self.path));
        loader
            .import(
                &Value::from(resource),
                r#type.map(str::as_bytes),
                ignore_errors,
                Some(self.file.as_bytes()),
                exclude,
            )
            .map_err(di)?;
        Ok(())
    }

    /// `parameters()`.
    pub fn parameters(&self) -> ParametersConfigurator {
        ParametersConfigurator::new(self.container.clone())
    }

    /// `services()`.
    pub fn services(&self) -> Result<ServicesConfigurator> {
        ServicesConfigurator::new(
            self.container.clone(),
            self.loader.clone(),
            Some(&self.path),
            self.anonymous_count.clone(),
        )
    }

    /// `env()`: the current environment, for conditional configuration.
    pub fn env(&self) -> Option<&str> {
        self.env.as_deref()
    }

    /// `withPath($path)`.
    #[must_use]
    pub fn with_path(&self, path: &str) -> Self {
        let mut clone = self.clone();
        clone.path = path.to_string();
        clone.file = path.to_string();
        clone.loader.file_loader().set_current_dir(&dirname(path));
        clone
    }
}

/// `\dirname($path)`.
pub(crate) fn dirname(path: &str) -> String {
    php2rs_compatibility_tools::value::path::dirname_str(path)
}

/// `param($name)`.
pub fn param(name: &str) -> ParamConfigurator {
    ParamConfigurator::new(name)
}

/// `service($serviceId)`.
pub fn service(service_id: &str) -> ReferenceConfigurator {
    ReferenceConfigurator::new(service_id)
}

/// `inline_service($class)`.
pub fn inline_service(class: Option<&str>) -> InlineServiceConfigurator {
    InlineServiceConfigurator::new(Definition::new(class, PhpArray::new()))
}

/// `lazy_proxy($serviceId, $interfaces)`: a reference to a service that is
/// injected as a lazy proxy. `interfaces` (a string or an array of
/// strings) are the interfaces of the proxy; an empty array proxies the
/// service's own class.
pub fn lazy_proxy(service_id: &str, interfaces: impl Into<Value>) -> ReferenceConfigurator {
    ReferenceConfigurator::lazy_proxy(service_id, interfaces.into())
}

fn processed_array(values: PhpArray) -> Result<PhpArray> {
    Ok(match process_value(Value::Array(values), true)? {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    })
}

/// `service_locator($values)`.
pub fn service_locator(values: PhpArray) -> Result<ServiceLocatorArgument> {
    Ok(ServiceLocatorArgument::new(processed_array(values)?))
}

/// `iterator($values)`.
pub fn iterator(values: PhpArray) -> Result<IteratorArgument> {
    Ok(IteratorArgument::new(processed_array(values)?))
}

/// `(array) $exclude` of a string, an array or null.
fn exclude_list(exclude: &Value) -> Vec<String> {
    match exclude {
        Value::Null => Vec::new(),
        Value::Array(a) => a
            .iter()
            .filter_map(|(_, v)| v.to_php_string())
            .map(|s| String::from_utf8_lossy(s.as_bytes()).into_owned())
            .collect(),
        other => other.to_php_string().map_or_else(Vec::new, |s| {
            vec![String::from_utf8_lossy(s.as_bytes()).into_owned()]
        }),
    }
}

fn opt_string(value: Option<&Value>) -> Option<String> {
    match value {
        None | Some(Value::Null) => None,
        Some(v) => v
            .to_php_string()
            .map(|s| String::from_utf8_lossy(s.as_bytes()).into_owned()),
    }
}

/// The arguments of `tagged_iterator()` and `tagged_locator()` after BC
/// detection: `(defaultIndexMethod, defaultPriorityMethod)` when either
/// is given (the deprecated signature), the exclusion list and
/// `excludeSelf`.
struct Tagged {
    legacy: Option<(Option<String>, Option<String>)>,
    exclude: Vec<String>,
    exclude_self: bool,
}

/// The detection both functions share: `$args` are `func_get_args()`
/// after `$tag` and `$indexAttribute`, `$named` the named arguments the
/// variadic `...$_` caught.
fn tagged_args(args: &[Value], named: &PhpArray) -> Tagged {
    let exclude = args
        .first()
        .cloned()
        .unwrap_or(Value::Array(PhpArray::new()));
    let exclude_self = args.get(1).cloned().unwrap_or(Value::Bool(true));
    let named_get = |key: &str| named.get(&php2rs_compatibility_tools::value::Key::from(key));
    let looks_like_method = |v: &Value| match v {
        Value::String(s) => {
            let b = s.as_bytes();
            b.starts_with(b"get") && b.get(3).is_some_and(u8::is_ascii_uppercase)
        }
        _ => false,
    };

    // func_num_args() > 4 || !is_bool($excludeSelf) || named
    // defaultIndexMethod/defaultPriorityMethod || a "getX" $exclude
    if args.len() > 2
        || !matches!(exclude_self, Value::Bool(_))
        || named_get("defaultIndexMethod").is_some()
        || named_get("defaultPriorityMethod").is_some()
        || looks_like_method(&exclude)
    {
        // [, , $defaultIndexMethod, $defaultPriorityMethod, $exclude,
        // $excludeSelf] = func_get_args() + [2 => null, null, [], true];
        let default_index = named_get("defaultIndexMethod")
            .filter(|v| !v.is_null())
            .or_else(|| args.first());
        let default_priority = named_get("defaultPriorityMethod")
            .filter(|v| !v.is_null())
            .or_else(|| args.get(1));
        let exclude = args
            .get(2)
            .cloned()
            .unwrap_or(Value::Array(PhpArray::new()));
        let exclude_self = args.get(3).is_none_or(Value::is_truthy);
        return Tagged {
            legacy: Some((opt_string(default_index), opt_string(default_priority))),
            exclude: exclude_list(&exclude),
            exclude_self,
        };
    }

    Tagged {
        legacy: None,
        exclude: exclude_list(&exclude),
        exclude_self: exclude_self.is_truthy(),
    }
}

/// `tagged_iterator($tag, $indexAttribute, $exclude, $excludeSelf)`.
pub fn tagged_iterator(
    tag: &str,
    index_attribute: Option<&str>,
    exclude: impl Into<Value>,
    exclude_self: bool,
) -> IteratorArgument {
    tagged_iterator_with(
        tag,
        index_attribute,
        &[exclude.into(), Value::Bool(exclude_self)],
        &PhpArray::new(),
    )
}

/// `tagged_iterator($tag, $indexAttribute, ...)` with PHP's arguments
/// after the index attribute as given (`args`, positional; `named`, the
/// named ones the variadic catches), for the deprecated
/// `$defaultIndexMethod, $defaultPriorityMethod` signature.
pub fn tagged_iterator_with(
    tag: &str,
    index_attribute: Option<&str>,
    args: &[Value],
    named: &PhpArray,
) -> IteratorArgument {
    let tagged = tagged_args(args, named);
    match tagged.legacy {
        // null !== false: the deprecated signature always passes them
        Some((index, priority)) => IteratorArgument::tagged_legacy(
            tag,
            index_attribute,
            index.as_deref(),
            false,
            priority.as_deref(),
            tagged.exclude,
            tagged.exclude_self,
        ),
        _ => IteratorArgument::tagged(
            tag,
            index_attribute,
            false,
            tagged.exclude,
            tagged.exclude_self,
        ),
    }
}

/// `tagged_locator($tag, $indexAttribute, $exclude, $excludeSelf)`.
pub fn tagged_locator(
    tag: &str,
    index_attribute: Option<&str>,
    exclude: impl Into<Value>,
    exclude_self: bool,
) -> ServiceLocatorArgument {
    tagged_locator_with(
        tag,
        index_attribute,
        &[exclude.into(), Value::Bool(exclude_self)],
        &PhpArray::new(),
    )
}

/// `tagged_locator()` with PHP's arguments as given, as
/// [`tagged_iterator_with()`].
pub fn tagged_locator_with(
    tag: &str,
    index_attribute: Option<&str>,
    args: &[Value],
    named: &PhpArray,
) -> ServiceLocatorArgument {
    let tagged = tagged_args(args, named);
    let iterator = match tagged.legacy {
        // null !== false: the deprecated signature always passes them
        Some((index, priority)) => IteratorArgument::tagged_legacy(
            tag,
            index_attribute,
            index.as_deref(),
            true,
            priority.as_deref(),
            tagged.exclude,
            tagged.exclude_self,
        ),
        _ => IteratorArgument::tagged(
            tag,
            index_attribute,
            true,
            tagged.exclude,
            tagged.exclude_self,
        ),
    };
    ServiceLocatorArgument::from_tagged(iterator)
}

/// `tagged_class_map($tag, $indexAttribute, $exclude)`: a class map by
/// resource tag name.
pub fn tagged_class_map(
    tag: &str,
    index_attribute: Option<&str>,
    exclude: impl Into<Value>,
) -> TaggedClassMapArgument {
    TaggedClassMapArgument::new(tag, index_attribute, exclude_list(&exclude.into()))
}

/// `expr($expression)`.
pub fn expr(expression: &str) -> ExpressionConfigurator {
    ExpressionConfigurator::new(expression)
}

/// `abstract_arg($description)`.
pub fn abstract_arg(description: &str) -> AbstractArgument {
    AbstractArgument::new(description)
}

/// `env($name)`.
pub fn env(name: &str) -> EnvConfigurator {
    EnvConfigurator::new(name)
}

/// `service_closure($serviceId)`.
pub fn service_closure(service_id: &str) -> ReferenceConfigurator {
    ReferenceConfigurator::closure(service_id)
}

/// `closure($callable)`: an inline `Closure::fromCallable()` service.
pub fn closure(callable: impl Into<Value>) -> Result<InlineServiceConfigurator> {
    InlineServiceConfigurator::new(Definition::with_class("Closure"))
        .factory(Value::Array(PhpArray::list([
            Value::from("Closure"),
            Value::from("fromCallable"),
        ])))?
        .args(PhpArray::list([callable.into()]))
}
