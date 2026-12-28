//! A URL generator over the `router` service of a container, a PHP object.
//!
//! Upstream: none

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::exception::{Class, Error};
use crate::request_context::RequestContext;
use crate::request_context_object::RequestContextObject;
use crate::url_generator::{ReferenceType, UrlGeneratorInterface};

/// The `router` service (or any `UrlGeneratorInterface` object) as a
/// generator: it calls the object's `generate()`.
#[derive(Debug)]
pub struct ServiceUrlGenerator {
    router: Value,
    context: OnceLock<RequestContext>,
}

impl ServiceUrlGenerator {
    /// The generator that calls `router`.
    #[must_use]
    pub const fn new(router: Value) -> Self {
        Self {
            router,
            context: OnceLock::new(),
        }
    }

    fn call(&self, method: &str, arguments: &[Value]) -> std::result::Result<Value, Error> {
        let Value::Object(router) = &self.router else {
            return Err(Error::new(
                Class::PhpError,
                format!("Call to a member function {method}() on null"),
            ));
        };
        router
            .call_method(method, arguments)
            .unwrap_or_else(|| {
                Err(Thrown::new(
                    "Error",
                    PhpString::from(format!(
                        "Call to undefined method {}::{method}()",
                        router.class()
                    )),
                    0,
                ))
            })
            .map_err(|thrown| {
                let class = Class::from_name(&thrown.class).unwrap_or(Class::PhpError);
                Error::new(class, thrown.message)
            })
    }
}

impl UrlGeneratorInterface for ServiceUrlGenerator {
    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> std::result::Result<PhpString, Error> {
        let url = self.call(
            "generate",
            &[
                Value::String(PhpString::from(name)),
                Value::Array(parameters),
                Value::Int(reference_type.value()),
            ],
        )?;
        Ok(url.to_php_string().unwrap_or_default())
    }

    fn set_context(&mut self, context: RequestContext) {
        self.context = OnceLock::from(context.clone());
        // The router keeps the context; a router that refuses it keeps its own.
        let _refused = self.call("setContext", &[RequestContextObject::value(context)]);
    }

    /// The router's context when it is first asked for.
    fn context(&self) -> &RequestContext {
        self.context.get_or_init(|| {
            self.call("getContext", &[])
                .ok()
                .and_then(|context| RequestContextObject::of(&context))
                .map_or_default(|context| context.get())
        })
    }
}
