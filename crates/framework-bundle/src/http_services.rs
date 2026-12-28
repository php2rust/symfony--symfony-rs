//! The constructors of the `HttpFoundation` services of `FrameworkBundle`
//! (`Resources/config/services.php`): `request_stack` and `url_helper`,
//! whose context is the router's (`RequestContextAwareInterface`) or a
//! `RequestContext`. Not upstream's.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::request_stack_object::{self, RequestStackObject};
use symfony_http_foundation::url_helper::{UrlContext, UrlContextProvider, UrlHelper};
use symfony_http_foundation::url_helper_object::{self, UrlHelperObject};
use symfony_routing::request_context::RequestContext;
use symfony_routing::request_context_object::RequestContextObject;

/// The context of a `RequestContextAwareInterface` service (the router):
/// its `getContext()` at each use, as `UrlHelper` asks for it.
#[derive(Debug)]
struct ContextAware(Value);

impl UrlContextProvider for ContextAware {
    fn url_context(&self) -> UrlContext {
        let context = match &self.0 {
            Value::Object(object) => object
                .call_method("getContext", &[])
                .and_then(Result::ok)
                .and_then(|context| RequestContextObject::of(&context)),
            _ => None,
        };
        context.map_or_else(
            || RequestContext::default().url_context(),
            |context| context.with(symfony_routing::request_context::RequestContext::url_context),
        )
    }
}

fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> symfony_dependency_injection::Result<Value>
    + Send
    + Sync
    + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the constructors of `RequestStack` and
/// `UrlHelper`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, request_stack_object::CLASS, |_| {
        Ok(RequestStackObject::value(RequestStack::default()))
    });
    add(registry, url_helper_object::CLASS, |arguments| {
        let argument = |i: i64, name: &str| {
            arguments
                .get(&Key::Int(i))
                .or_else(|| arguments.get(&Key::from(name)))
                .cloned()
                .unwrap_or_default()
        };
        let stack = RequestStackObject::stack(&argument(0, "requestStack")).unwrap_or_default();
        let context = argument(1, "requestContext");
        let provider: Option<Arc<dyn UrlContextProvider>> = if context.is_null() {
            None
        } else if let Some(context) = RequestContextObject::of(&context) {
            Some(context)
        } else {
            Some(Arc::new(ContextAware(context)))
        };
        Ok(UrlHelperObject::value(UrlHelper::new(stack, provider)))
    });
}
