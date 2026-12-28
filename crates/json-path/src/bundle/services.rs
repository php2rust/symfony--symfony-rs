//! The run-time constructors of the crawler of `JsonPathBundle`
//! (feature `dependency-injection`).
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::bundle_support::service::{
    Service, add_class, argument, type_error,
};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::object::arc_of;
use symfony_dependency_injection::service_locator::ServiceLocator;

use crate::functions::{FunctionMetadata, FunctionsProvider, JsonPathFunction};
use crate::{FunctionReturnType, JsonPathCrawler};

/// `JsonPathCrawler::class`.
pub const JSON_PATH_CRAWLER: &str = "Symfony\\Component\\JsonPath\\JsonPathCrawler";
/// `JsonPathCrawlerInterface::class`.
pub const JSON_PATH_CRAWLER_INTERFACE: &str =
    "Symfony\\Component\\JsonPath\\JsonPathCrawlerInterface";

/// The functions of a container: invokable services by name.
struct LocatedFunctions(Arc<ServiceLocator>);

impl FunctionsProvider for LocatedFunctions {
    fn has(&self, name: &str) -> bool {
        self.0.has(name)
    }

    fn get(&self, name: &str) -> Option<JsonPathFunction> {
        if !self.0.has(name) {
            return None;
        }
        let functions = Arc::clone(&self.0);
        let name = name.to_owned();
        Some(Arc::new(move |arguments| {
            let service = functions.get(&name).map_err(|e| e.message())?;
            let class = service.debug_type();
            service
                .as_object()
                .and_then(|function| function.call_method("__invoke", arguments))
                .ok_or_else(|| format!("Object of type {class} is not callable"))?
                .map_err(|e| e.message.to_string_lossy().into_owned())
        }))
    }
}

/// `$functionsMetadata`.
fn functions_metadata(metadata: &Value) -> HashMap<String, FunctionMetadata> {
    let mut functions = HashMap::new();
    for (name, function) in metadata.as_array().into_iter().flatten() {
        let get = |key: &str| function.as_array().and_then(|f| f.get(&Key::from(key)));
        let return_type = get("return_type")
            .and_then(Value::as_object)
            .and_then(|case| case.downcast_ref::<EnumCase>())
            .and_then(|case| case.value()?.to_php_string())
            .and_then(|value| FunctionReturnType::from_value(&value.to_string_lossy()));
        let arity = match get("arity") {
            Some(Value::Int(arity)) => usize::try_from(*arity).ok(),
            _ => None,
        };
        let name = name.to_value().to_php_string().unwrap_or_default();
        functions.insert(
            name.to_string_lossy().into_owned(),
            FunctionMetadata { arity, return_type },
        );
    }
    functions
}

/// `new JsonPathCrawler($functionsProvider, $functionsMetadata)`.
fn new_json_path_crawler(arguments: &PhpArray) -> Result<Value> {
    let provider: Option<Arc<dyn FunctionsProvider>> =
        match argument(arguments, 0, "functionsProvider") {
            Value::Null => None,
            given => Some(Arc::new(LocatedFunctions(
                arc_of::<ServiceLocator>(&given).ok_or_else(|| {
                    type_error(
                        JSON_PATH_CRAWLER,
                        0,
                        "functionsProvider",
                        "?Psr\\Container\\ContainerInterface",
                        &given,
                    )
                })?,
            ))),
        };
    let metadata = functions_metadata(&argument(arguments, 1, "functionsMetadata"));
    Ok(
        Service::new(JSON_PATH_CRAWLER, JsonPathCrawler::new(provider, metadata))
            .implementing(&[JSON_PATH_CRAWLER_INTERFACE])
            .into_value(),
    )
}

/// Declares the constructor of `JsonPathCrawler` to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_class(
        registry,
        JSON_PATH_CRAWLER,
        &[JSON_PATH_CRAWLER_INTERFACE],
        new_json_path_crawler,
    );
}
