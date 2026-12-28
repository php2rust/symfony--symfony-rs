//! Port of Symfony\Component\Routing\DependencyInjection\RequestContextResetter.php:
//! keeps the request context as it was configured, and restores it on
//! `reset()` (the `kernel.reset` tag).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing DependencyInjection/RequestContextResetter.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::request_context::RequestContext;
use crate::request_context_object::RequestContextObject;

/// `Symfony\Component\Routing\DependencyInjection\RequestContextResetter`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\DependencyInjection\\RequestContextResetter";

/// `RequestContextResetter`.
#[derive(Debug, Default)]
pub struct RequestContextResetter {
    state: Mutex<Option<(Arc<RequestContextObject>, RequestContext)>>,
}

impl RequestContextResetter {
    /// `__invoke($context)`: keeps the context and a clone of it.
    pub fn invoke(&self, context: Arc<RequestContextObject>) {
        let initial_context = context.get();
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((context, initial_context));
    }

    /// `reset()`: the context set back to the clone's base URL, path,
    /// method, host, scheme, ports, query string and parameters.
    pub fn reset(&self) -> Result<(), Thrown> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((context, initial_context)) = &*state else {
            return Err(Thrown::new(
                "Error",
                format!(
                    "Typed property {CLASS}::$context must not be accessed before initialization"
                ),
                0,
            ));
        };
        context.with_mut(|context| {
            context
                .set_base_url(initial_context.base_url())
                .set_path_info(initial_context.path_info())
                .set_method(initial_context.method())
                .set_host(initial_context.host())
                .set_scheme(initial_context.scheme())
                .set_http_port(initial_context.http_port())
                .set_https_port(initial_context.https_port())
                .set_query_string(Some(initial_context.query_string()))
                .set_parameters(initial_context.parameters().clone());
        });
        Ok(())
    }
}

impl PhpObject for RequestContextResetter {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned(), "reset".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "__invoke" => match arguments.first().and_then(RequestContextObject::of) {
                Some(context) => {
                    self.invoke(context);
                    Ok(Value::Null)
                }
                None => Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{CLASS}::__invoke(): Argument #1 ($context) must be of type Symfony\\Component\\Routing\\RequestContext, {} given",
                        arguments
                            .first()
                            .map_or_else(|| "null".to_owned(), Value::debug_type)
                    ),
                    0,
                )),
            },
            "reset" => self.reset().map(|()| Value::Null),
            _ => return None,
        })
    }
}
