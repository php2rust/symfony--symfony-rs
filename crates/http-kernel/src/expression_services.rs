//! The constructors of the expression services of a container:
//! `ExpressionLanguage`, `ConstantFunctionProvider`, the
//! `CompiledExpressionLanguage` that decorates a language,
//! `ExpressionCollector`, `ExpressionLanguageCacheWarmer` and
//! `ExpressionLintCommand`.
//!
//! A language keeps the parsed expressions in memory only: its cache pool
//! is not used. Rust runs no PHP files of compiled expressions, so a
//! `CompiledExpressionLanguage` evaluates with the language it decorates,
//! and its cache warmer only checks the listed expressions, an invalid one
//! of which fails the warm-up.
//!
//! Upstream: symfony/http-kernel CacheWarmer/ExpressionLanguageCacheWarmer.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_console::application::SharedCommand;
use symfony_dependency_injection::class_metadata::{ClassRegistry, current_class_registry};
use symfony_dependency_injection::expression_language::{
    Provider, with_constants as container_language,
};
use symfony_dependency_injection::service_object::{ServiceObject, initialize_lazy_object};
use symfony_dependency_injection::{Error, ErrorKind, Result};
use symfony_expression_language::application_constants;
use symfony_expression_language::constant_function_provider::{self, ConstantFunctionProvider};
use symfony_expression_language::expression_function::ExpressionFunctionProvider;
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_expression_language::parser::IGNORE_UNKNOWN_VARIABLES;
use symfony_expression_language::syntax_error::Error as ExpressionError;

use crate::cache_warmer::CACHE_WARMER_INTERFACE;
use crate::cache_warmer::expression_collector::{CollectedExpression, ExpressionCollector};
use crate::expression_functions::{self, ObjectProvider, function_of, registered};
use crate::expression_lint_command::{self, ExpressionLintCommand};
use crate::services::{add, arc_of, argument, iterable_entries, type_error};

/// `ExpressionLanguage::class`.
pub const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";
/// The `ExpressionLanguage` of the component `DependencyInjection`.
pub const CONTAINER_EXPRESSION_LANGUAGE: &str =
    "Symfony\\Component\\DependencyInjection\\ExpressionLanguage";
/// `CompiledExpressionLanguage::class`.
pub const COMPILED_EXPRESSION_LANGUAGE: &str =
    "Symfony\\Component\\ExpressionLanguage\\CompiledExpressionLanguage";
/// `ExpressionLanguageCacheWarmer::class`.
pub const EXPRESSION_LANGUAGE_CACHE_WARMER: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\ExpressionLanguageCacheWarmer";
/// `ExpressionFunctionProviderInterface::class`.
const PROVIDER_INTERFACE: &str =
    "Symfony\\Component\\ExpressionLanguage\\ExpressionFunctionProviderInterface";

/// An expression error as the container's exception.
fn expression_error(e: &ExpressionError) -> Error {
    Error::from_thrown(&e.to_thrown())
}

/// A provider of expression functions as a PHP value.
#[derive(Clone)]
pub struct FunctionProviderObject {
    class: &'static str,
    provider: Arc<dyn ExpressionFunctionProvider + Send + Sync>,
}

impl fmt::Debug for FunctionProviderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(self.class).finish_non_exhaustive()
    }
}

impl FunctionProviderObject {
    /// `provider` as an object of `class`.
    pub fn value(
        class: &'static str,
        provider: Arc<dyn ExpressionFunctionProvider + Send + Sync>,
    ) -> Value {
        Value::new_object(Self { class, provider })
    }

    /// The provider that `value` holds, or the object of an application's
    /// own provider class.
    pub fn of(value: &Value) -> Option<Arc<dyn ExpressionFunctionProvider + Send + Sync>> {
        let object = value.as_object()?;
        if let Some(object) = object.downcast_ref::<Self>() {
            return Some(Arc::clone(&object.provider));
        }
        object
            .instance_of(PROVIDER_INTERFACE)
            .then(|| Arc::new(ObjectProvider::new(object.clone())) as Arc<_>)
    }
}

impl PhpObject for FunctionProviderObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [self.class, PROVIDER_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }
}

/// An `ExpressionLanguage` as a PHP value.
pub struct ExpressionLanguageObject {
    class: &'static str,
    language: Mutex<Arc<ExpressionLanguage>>,
}

impl fmt::Debug for ExpressionLanguageObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(self.class).finish_non_exhaustive()
    }
}

impl ExpressionLanguageObject {
    /// `language` as an object of `class`.
    pub fn value(class: &'static str, language: Arc<ExpressionLanguage>) -> Value {
        Value::new_object(Self {
            class,
            language: Mutex::new(language),
        })
    }

    /// The language that `value` holds. A lazy service is created now;
    /// `None` too when its creation fails (see [`Self::created`]).
    pub fn of(value: &Value) -> Option<Arc<ExpressionLanguage>> {
        Self::created(value).ok().flatten()
    }

    /// The language that `value` holds. A lazy service is created now.
    ///
    /// # Errors
    ///
    /// What the creation of the lazy service throws.
    pub fn created(value: &Value) -> Result<Option<Arc<ExpressionLanguage>>> {
        let value = initialize_lazy_object(value)?;
        Ok(value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(Self::language))
    }

    fn language(&self) -> Arc<ExpressionLanguage> {
        Arc::clone(&self.language.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// `registerProvider($provider)`.
    fn register_provider(&self, provider: &Value) -> std::result::Result<(), Thrown> {
        let given = FunctionProviderObject::of(provider).ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!(
                    "{EXPRESSION_LANGUAGE}::registerProvider(): Argument #1 ($provider) must be of type {PROVIDER_INTERFACE}, {} given",
                    provider.debug_type()
                ),
                0,
            )
        })?;
        self.change(|language| language.register_provider(&*given))
    }

    /// Changes the functions of the language.
    fn change(
        &self,
        change: impl FnOnce(&mut ExpressionLanguage) -> std::result::Result<(), ExpressionError>,
    ) -> std::result::Result<(), Thrown> {
        let mut language = self.language.lock().unwrap_or_else(PoisonError::into_inner);
        change(Arc::make_mut(&mut language)).map_err(|e| e.to_thrown())
    }

    /// `clone $language`; `None` for another value.
    pub fn cloned(value: &Value) -> Option<Value> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        let copy = ExpressionLanguage::clone(&object.language());
        Some(Self::value(object.class, Arc::new(copy)))
    }
}

impl PhpObject for ExpressionLanguageObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [self.class, EXPRESSION_LANGUAGE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        [
            "compile",
            "evaluate",
            "lint",
            "register",
            "addFunction",
            "registerProvider",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let expression = || {
            arguments
                .first()
                .and_then(Value::to_php_string)
                .unwrap_or_default()
        };
        let array = arguments.get(1).and_then(Value::as_array);
        let array = array.cloned().unwrap_or_default();
        let result = match name.to_ascii_lowercase().as_str() {
            "compile" => self
                .language()
                .compile(expression(), &array)
                .map(Value::from),
            "evaluate" => self.language().evaluate(expression(), &array),
            "lint" => {
                let flags = arguments
                    .get(2)
                    .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
                self.language()
                    .lint(expression(), &array, u32::try_from(flags).unwrap_or(0))
                    .map(|()| Value::Null)
            }
            "register" | "addfunction" => {
                let function = if name.eq_ignore_ascii_case("register") {
                    registered(arguments)
                } else {
                    function_of(arguments.first().unwrap_or(&Value::Null))
                };
                let added = function
                    .and_then(|function| self.change(|language| language.add_function(function)));
                return Some(added.map(|()| Value::Null));
            }
            "registerprovider" => {
                let provider = arguments.first().unwrap_or(&Value::Null);
                return Some(self.register_provider(provider).map(|()| Value::Null));
            }
            _ => return None,
        };
        Some(result.map_err(|e| e.to_thrown()))
    }
}

/// `new ConstantFunctionProvider($allowedConstants)`, for the constants of
/// the application as they are now.
fn constant_function_provider(arguments: &PhpArray) -> Result<Value> {
    let allowed: Vec<String> = argument(arguments, 0, "allowedConstants")
        .as_array()
        .into_iter()
        .flat_map(PhpArray::values)
        .filter_map(Value::to_php_string)
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    let allowed: Vec<&str> = allowed.iter().map(String::as_str).collect();
    let provider =
        ConstantFunctionProvider::new(&allowed, Arc::new(application_constants::current()))
            .map_err(|e| expression_error(&e))?;
    Ok(FunctionProviderObject::value(
        constant_function_provider::CLASS,
        Arc::new(provider),
    ))
}

/// `new ExpressionLanguage($cache, $providers)`: the object of `class`
/// that `make` gives for the providers.
fn language(
    arguments: &PhpArray,
    class: &'static str,
    make: impl FnOnce(&[Provider]) -> Result<ExpressionLanguage>,
) -> Result<Value> {
    let providers = iterable_entries(&argument(arguments, 1, "providers"))?
        .into_iter()
        .map(|(_, provider)| {
            FunctionProviderObject::of(&provider).ok_or_else(|| {
                type_error(
                    class,
                    1,
                    "providers",
                    &format!("iterable<{PROVIDER_INTERFACE}>"),
                    &provider,
                )
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(ExpressionLanguageObject::value(
        class,
        Arc::new(make(&providers)?),
    ))
}

/// The expression languages of an iterable argument, by their service id.
fn languages(value: &Value) -> Result<Vec<(String, Arc<ExpressionLanguage>)>> {
    let mut languages = Vec::new();
    for (id, language) in iterable_entries(value)? {
        if let Some(language) = ExpressionLanguageObject::created(&language)? {
            languages.push((String::from_utf8_lossy(&id.bytes()).into_owned(), language));
        }
    }
    Ok(languages)
}

/// The collector argument of the class `class`.
fn collector(arguments: &PhpArray, class: &str, position: i64) -> Result<Arc<ExpressionCollector>> {
    let value = argument(arguments, position, "collector");
    arc_of::<ExpressionCollector>(&value).ok_or_else(|| {
        type_error(
            class,
            position,
            "collector",
            ExpressionCollector::CLASS,
            &value,
        )
    })
}

/// `new ExpressionCollector($controllers, $attributes, $expressions)`,
/// with the classes of the container.
#[expect(clippy::unnecessary_wraps, reason = "a class registry constructor")]
fn expression_collector(arguments: &PhpArray) -> Result<Value> {
    let array = |position, name| {
        argument(arguments, position, name)
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    let controllers = array(0, "controllers")
        .values()
        .filter_map(Value::to_php_string)
        .map(|class| class.to_string_lossy().into_owned())
        .collect();
    Ok(Value::new_object(ExpressionCollector::new(
        current_class_registry().unwrap_or_default(),
        controllers,
        array(1, "attributes"),
        array(2, "expressions"),
    )))
}

impl PhpObject for ExpressionCollector {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `ExpressionLanguageCacheWarmer`, without the files it writes in PHP.
struct ExpressionLanguageCacheWarmer {
    languages: Value,
    files: PhpArray,
    collector: Arc<ExpressionCollector>,
}

impl fmt::Debug for ExpressionLanguageCacheWarmer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExpressionLanguageCacheWarmer")
            .field("files", &self.files)
            .finish_non_exhaustive()
    }
}

impl ExpressionLanguageCacheWarmer {
    /// `warmUp($cacheDir, $buildDir)`: listed expressions come from the
    /// configuration, an invalid one fails the warm-up.
    fn warm_up(&self, build_dir: Option<&Value>) -> std::result::Result<Value, Thrown> {
        if build_dir.is_some_and(Value::is_truthy) {
            let languages = languages(&self.languages)
                .map_err(symfony_dependency_injection::exception::to_thrown)?;
            for (id, language) in languages {
                let file = self.files.get(&Key::from(id.as_str()));
                if !file.is_some_and(Value::is_truthy) {
                    continue;
                }
                for collected in self.collector.get_listed_expressions(&id) {
                    lint(&language, &collected).map_err(|e| e.to_thrown())?;
                }
            }
        }
        Ok(Value::Array(PhpArray::new()))
    }
}

/// `$expressionLanguage->lint($collected->expression, ...)`.
fn lint(
    language: &ExpressionLanguage,
    collected: &CollectedExpression,
) -> std::result::Result<(), ExpressionError> {
    let flags = if collected.variables.is_none() {
        IGNORE_UNKNOWN_VARIABLES
    } else {
        0
    };
    let names = collected.variables.iter().flatten();
    let names = PhpArray::list(names.map(|name| Value::from(name.as_str())));
    language.lint(collected.text(), &names, flags)
}

impl PhpObject for ExpressionLanguageCacheWarmer {
    fn class(&self) -> &str {
        EXPRESSION_LANGUAGE_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [EXPRESSION_LANGUAGE_CACHE_WARMER, CACHE_WARMER_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        ["isOptional", "warmUp"].map(str::to_owned).to_vec()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "isoptional" => Some(Ok(Value::Bool(true))),
            "warmup" => Some(self.warm_up(arguments.get(1))),
            _ => None,
        }
    }
}

/// Declares the constructors to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(
        registry,
        constant_function_provider::CLASS,
        constant_function_provider,
    );
    add(registry, EXPRESSION_LANGUAGE, |arguments| {
        language(arguments, EXPRESSION_LANGUAGE, |providers| {
            let providers: Vec<&dyn ExpressionFunctionProvider> = providers
                .iter()
                .map(|provider| &**provider as &dyn ExpressionFunctionProvider)
                .collect();
            ExpressionLanguage::with(None, &providers).map_err(|e| expression_error(&e))
        })
    });
    add(registry, CONTAINER_EXPRESSION_LANGUAGE, |arguments| {
        for (position, name) in [(2, "serviceCompiler"), (3, "getEnv")] {
            let value = argument(arguments, position, name);
            if !value.is_null() {
                // only the container itself gives them
                return Err(type_error(
                    CONTAINER_EXPRESSION_LANGUAGE,
                    position,
                    name,
                    "null",
                    &value,
                ));
            }
        }
        language(arguments, CONTAINER_EXPRESSION_LANGUAGE, |providers| {
            let constants = Arc::new(application_constants::current());
            container_language(None, providers, None, None, constants)
        })
    });
    expression_functions::register_classes(registry);
    add(registry, COMPILED_EXPRESSION_LANGUAGE, |arguments| {
        let value = argument(arguments, 0, "expressionLanguage");
        // the subclass of a component is the language as it is
        Ok(match ExpressionLanguageObject::created(&value)? {
            Some(language) => {
                ExpressionLanguageObject::value(COMPILED_EXPRESSION_LANGUAGE, language)
            }
            None => initialize_lazy_object(&value)?,
        })
    });
    add(registry, ExpressionCollector::CLASS, expression_collector);
    add(registry, EXPRESSION_LANGUAGE_CACHE_WARMER, |arguments| {
        Ok(Value::new_object(ExpressionLanguageCacheWarmer {
            languages: argument(arguments, 0, "expressionLanguages"),
            files: argument(arguments, 1, "files")
                .as_array()
                .cloned()
                .unwrap_or_default(),
            collector: collector(arguments, EXPRESSION_LANGUAGE_CACHE_WARMER, 2)?,
        }))
    });
    add(registry, expression_lint_command::CLASS, |arguments| {
        let command = ExpressionLintCommand::command(
            languages(&argument(arguments, 0, "expressionLanguages"))?,
            collector(arguments, expression_lint_command::CLASS, 1)?,
        )
        .map_err(|e| Error::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
        Ok(SharedCommand::new(command).to_value())
    });
    for (class, parameters) in ATTRIBUTES {
        add(registry, class, move |arguments| {
            let mut attribute = ServiceObject::new(*class);
            for (position, name) in (0..).zip(*parameters) {
                attribute = attribute.with_property(name, argument(arguments, position, name));
            }
            Ok(attribute.into_value())
        });
    }
}

/// The controller attributes that hold expressions, with the names of their
/// constructors' parameters: the collector reads the attributes that the
/// class metadata of an application gives.
const ATTRIBUTES: &[(&str, &[&str])] = &[
    (
        "Symfony\\Component\\HttpKernel\\Attribute\\Cache",
        &[
            "expires",
            "maxage",
            "smaxage",
            "public",
            "mustRevalidate",
            "vary",
            "lastModified",
            "etag",
            "maxStale",
            "staleWhileRevalidate",
            "staleIfError",
            "noStore",
            "if",
            "target",
        ],
    ),
    (
        "Symfony\\Component\\HttpKernel\\Attribute\\MapQueryString",
        &["serializationContext", "validationGroups"],
    ),
    (
        "Symfony\\Component\\HttpKernel\\Attribute\\MapRequestPayload",
        &["acceptFormat", "serializationContext", "validationGroups"],
    ),
    (
        "Symfony\\Component\\HttpKernel\\Attribute\\RateLimit",
        &["limiter", "key", "tokens", "methods", "exposeHeaders", "if"],
    ),
    (
        "Symfony\\Component\\HttpKernel\\Attribute\\Lock",
        &["key", "factory", "ttl", "blocking", "methods", "read"],
    ),
];
