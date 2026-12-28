//! Port of Symfony\Bundle\TwigBundle\Routing\TemplateRouteProcessor.php:
//! turns the `_template` default of routes, set by their `template` key,
//! into a call to [`TemplateController`](crate::controller).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle Routing/TemplateRouteProcessor.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_routing::exception::Error;
use symfony_routing::route_collection::{
    ROUTE_COLLECTION_CLASS, RouteCollection, RouteCollectionObject,
};

use crate::controller::template_controller;

/// `TemplateRouteProcessor::class`.
pub const CLASS: &str = "Symfony\\Bundle\\TwigBundle\\Routing\\TemplateRouteProcessor";

/// `TemplateRouteProcessor`.
#[derive(Debug, Clone, Copy, Default)]
pub struct TemplateRouteProcessor;

/// `InvalidArgumentException` about the route `name`.
fn conflict(name: &[u8], with: &str) -> Thrown {
    let message = [
        b"The route \"",
        name,
        b"\" must not define both the \"_template\" default and ",
        with.as_bytes(),
        b".",
    ]
    .concat();
    Thrown::new("InvalidArgumentException", PhpString::from(message), 0)
}

fn thrown(error: &Error) -> Thrown {
    Thrown::new(error.class().name(), error.message().clone(), 0)
}

impl TemplateRouteProcessor {
    /// `__invoke($routes)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when a route also defines a
    /// `template` default or placeholder; what compiling a route throws.
    pub fn invoke(routes: &mut RouteCollection) -> Result<(), Thrown> {
        let names: Vec<Vec<u8>> = routes
            .all()
            .into_iter()
            .map(|(name, _)| name.as_bytes().to_vec())
            .collect();
        for name in names {
            let Some(route) = routes.get_mut(&name).map_err(|e| thrown(&e))? else {
                continue;
            };
            // a controller set by an import wins, the same way it wins over the "controller" key of the route
            if route.has_default(b"_controller") {
                continue;
            }
            let Some(template) = route
                .default_value(b"_template")
                .filter(|template| !template.is_null())
                .cloned()
            else {
                continue;
            };

            if route.has_default(b"template") {
                return Err(conflict(&name, "the \"template\" default"));
            }

            let variables = route.compile().map_err(|e| thrown(&e))?.variables();
            if variables
                .values()
                .any(|variable| matches!(variable, Value::String(v) if v.as_bytes() == b"template"))
            {
                return Err(conflict(&name, "a \"{template}\" placeholder"));
            }

            let mut defaults = PhpArray::new();
            defaults.insert(
                Key::from("_controller"),
                Value::from(format!("{}::templateAction", template_controller::CLASS)),
            );
            defaults.insert(Key::from("template"), template);
            for (key, value) in route.defaults().iter() {
                if key.bytes().as_ref() != b"_template" {
                    defaults.insert(key.clone(), value.clone());
                }
            }
            route.set_defaults(&defaults).map_err(|e| thrown(&e))?;
        }
        Ok(())
    }
}

impl PhpObject for TemplateRouteProcessor {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("__invoke") {
            return None;
        }
        let Some(routes) = arguments.first().and_then(RouteCollectionObject::of) else {
            let given = arguments
                .first()
                .map_or_else(|| "none".to_owned(), Value::debug_type);
            return Some(Err(Thrown::new(
                "TypeError",
                format!(
                    "{CLASS}::__invoke(): Argument #1 ($routes) must be of type {ROUTE_COLLECTION_CLASS}, {given} given"
                ),
                0,
            )));
        };
        let result = Self::invoke(&mut routes.lock());
        Some(result.map(|()| Value::Null))
    }
}

/// Declares the class and its constructor to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    registry.add_class(
        ClassMetadata::class(CLASS)
            .with_constructor(|_| Ok(Value::new_object(TemplateRouteProcessor))),
    );
}
