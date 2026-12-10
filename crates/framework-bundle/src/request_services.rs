//! The constructors of the request-handling services of `FrameworkBundle`
//! (`Resources/config/web.php`, `routing.php`, `error_renderer.php`), so
//! that a booted kernel handles a request: those of `HttpKernel`
//! ([`symfony_http_kernel::services`]), `FrameworkBundle`'s
//! `ControllerResolver`, `router_listener` over the `router` service, and
//! `RuntimeModeErrorRendererSelector::select()`. Not upstream's.
//!
//! `ControllerResolver` is `ContainerControllerResolver`: what it adds
//! (`setContainer()` on an `AbstractController`) waits for
//! `AbstractController`, which is not ported.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Handle, PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::{Error, ErrorKind};
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::router_listener::{
    self, Matcher, Options, RequestMatcherInterface, RouterListener,
};
use symfony_http_kernel::services::{arc_of, argument, container_error};
use symfony_routing::request_context::RequestContext;
use symfony_routing::request_context_object::RequestContextObject;
use symfony_routing::router::RouterError;

use crate::routing::RouterObject;

/// `Symfony\Bundle\FrameworkBundle\Controller\ControllerResolver`.
pub const CONTROLLER_RESOLVER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Controller\\ControllerResolver";

/// The `router` service as `RouterListener`'s matcher: the router matches
/// the request (`matchRequest()`) in its shared context.
struct RouterMatcher(Arc<RouterObject>);

impl RequestMatcherInterface for RouterMatcher {
    fn match_request(&self, request: &RequestHandle) -> Result<PhpArray, Throwable> {
        let mut router = self.0.lock();
        request
            .with_mut(|r| router.match_request(r))
            .map_err(|e| match e {
                RouterError::Routing(e) => Arc::new(e) as Throwable,
                RouterError::Config(e) => Arc::new(e) as Throwable,
            })
    }

    fn get_context(&self) -> Option<Handle<RequestContext>> {
        Some(self.0.context().handle())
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

/// `new RouterListener($matcher, $requestStack, $context, $logger,
/// $projectDir, $debug)` with the `router` service as the matcher.
fn router_listener(arguments: &PhpArray) -> symfony_dependency_injection::Result<Value> {
    let matcher = argument(arguments, 0, "matcher");
    let Some(router) = arc_of::<RouterObject>(&matcher) else {
        return Err(Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{}::__construct(): Argument #1 ($matcher) must be of type Symfony\\Component\\Routing\\Matcher\\UrlMatcherInterface|Symfony\\Component\\Routing\\Matcher\\RequestMatcherInterface, {} given",
                router_listener::CLASS,
                matcher.debug_type()
            ),
        ));
    };
    let context = argument(arguments, 2, "context");
    let project_dir = argument(arguments, 4, "projectDir");
    let listener = RouterListener::new(
        Matcher::Request(Arc::new(RouterMatcher(router))),
        RequestStackObject::stack(&argument(arguments, 1, "requestStack")).unwrap_or_default(),
        Options {
            context: RequestContextObject::of(&context).map(|c| c.handle()),
            logger: logger_of(&argument(arguments, 3, "logger")),
            project_dir: project_dir
                .to_php_string()
                .filter(|_| !project_dir.is_null()),
            debug: argument(arguments, 5, "debug").is_truthy(),
        },
    )
    .map_err(|e| container_error(&e))?;
    Ok(CallableObject::subscriber(Arc::new(listener)).into_value())
}

/// Declares to `registry` the constructors a booted kernel needs to
/// handle a request.
pub fn register_classes(registry: &mut ClassRegistry) {
    symfony_http_kernel::services::register_classes(registry);
    add(registry, CONTROLLER_RESOLVER, |arguments| {
        symfony_http_kernel::services::controller_resolver(CONTROLLER_RESOLVER, arguments)
    });
    add(registry, router_listener::CLASS, router_listener);
    crate::error_handler::register_classes(registry);
}
