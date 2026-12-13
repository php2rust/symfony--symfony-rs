//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver\ServiceValueResolver.php:
//! the service keyed by the `_controller` attribute and the argument's
//! name, from the controller's service locator.
//!
//! The container's entry for the controller is a PHP object answering
//! `has()` and `get()`, the dependency injection `ServiceLocator` as a rule;
//! its `RuntimeException` becomes a `NearMissValueResolverException`.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver/ServiceValueResolver.php

use std::sync::Arc;

use php_value::{Key, PhpString, Value};
use psr_container::ContainerInterface;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::argument_resolver::ValueResolverInterface;
use crate::controller_metadata::ArgumentMetadata;
use crate::exception::{PhpClass, PhpException, Throwable};

/// `Symfony\Component\DependencyInjection\Exception\RuntimeException`.
const DI_RUNTIME_EXCEPTION: &str =
    "Symfony\\Component\\DependencyInjection\\Exception\\RuntimeException";

/// `ServiceValueResolver`.
#[derive(Clone)]
pub struct ServiceValueResolver {
    container: Arc<dyn ContainerInterface>,
}

impl std::fmt::Debug for ServiceValueResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServiceValueResolver")
            .finish_non_exhaustive()
    }
}

/// What the controller's locator threw: its message and code, and the
/// throwable; `runtime` for the dependency injection `RuntimeException`.
struct LocatorError {
    message: PhpString,
    code: i64,
    runtime: bool,
    throwable: Throwable,
}

impl ServiceValueResolver {
    /// The class name.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\ServiceValueResolver";

    /// `new ServiceValueResolver($container)`.
    pub fn new(container: Arc<dyn ContainerInterface>) -> Self {
        Self { container }
    }

    /// `$this->container->get($controller)`.
    fn locator(&self, controller: &str) -> Result<Value, Throwable> {
        self.container.get(controller.as_bytes())
    }
}

/// `$locator->has($name)`.
fn locator_has(locator: &Value, name: &str) -> Result<bool, Throwable> {
    let Value::Object(object) = locator else {
        return Err(PhpException::new(
            PhpClass::Error,
            format!(
                "Call to a member function has() on {}",
                locator.debug_type()
            ),
        )
        .throwable());
    };
    if let Some(locator) = object.downcast_ref::<ServiceLocator>() {
        return Ok(locator.has(name));
    }
    match object.call_method("has", &[Value::string(name)]) {
        Some(Ok(value)) => Ok(value.is_truthy()),
        Some(Err(thrown)) => Err(Arc::new(thrown)),
        None => Err(undefined_method(object.class(), "has")),
    }
}

/// `$locator->get($name)`.
fn locator_get(locator: &Value, name: &str) -> Result<Value, LocatorError> {
    let Value::Object(object) = locator else {
        return Err(other(
            PhpException::new(
                PhpClass::Error,
                format!(
                    "Call to a member function get() on {}",
                    locator.debug_type()
                ),
            )
            .throwable(),
        ));
    };
    if let Some(locator) = object.downcast_ref::<ServiceLocator>() {
        return locator.get(name).map_err(|e| LocatorError {
            message: PhpString::from(e.message()),
            code: e.code(),
            runtime: e.instance_of(DI_RUNTIME_EXCEPTION),
            throwable: Arc::new(e),
        });
    }
    match object.call_method("get", &[Value::string(name)]) {
        Some(Ok(value)) => Ok(value),
        Some(Err(thrown)) => Err(LocatorError {
            message: thrown.message.clone(),
            code: thrown.code,
            runtime: thrown
                .class
                .trim_start_matches('\\')
                .eq_ignore_ascii_case(DI_RUNTIME_EXCEPTION),
            throwable: Arc::new(thrown),
        }),
        None => Err(other(undefined_method(object.class(), "get"))),
    }
}

fn other(throwable: Throwable) -> LocatorError {
    LocatorError {
        message: PhpString::default(),
        code: 0,
        runtime: false,
        throwable,
    }
}

fn undefined_method(class: &str, method: &str) -> Throwable {
    PhpException::new(
        PhpClass::Error,
        format!("Call to undefined method {class}::{method}()"),
    )
    .throwable()
}

/// `str_replace($search, $replace, $subject)`.
fn str_replace(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    if search.is_empty() {
        return subject.to_vec();
    }
    let mut out = Vec::with_capacity(subject.len());
    let mut rest = subject;
    while let Some(i) = rest.windows(search.len()).position(|w| w == search) {
        out.extend_from_slice(&rest[..i]);
        out.extend_from_slice(replace);
        rest = &rest[i + search.len()..];
    }
    out.extend_from_slice(rest);
    out
}

/// `preg_replace('/service "\.service_locator\.[^"]++"/', $replace,
/// $subject)`.
fn replace_locator_ids(subject: &[u8], replace: &[u8]) -> Vec<u8> {
    const PREFIX: &[u8] = b"service \".service_locator.";
    let mut out = Vec::with_capacity(subject.len());
    let mut rest = subject;
    while let Some(i) = rest.windows(PREFIX.len()).position(|w| w == PREFIX) {
        let after = &rest[i + PREFIX.len()..];
        // `[^"]++` then `"`: one or more non-quotes, then the quote.
        match after.iter().position(|&b| b == b'"') {
            Some(end) if end > 0 => {
                out.extend_from_slice(&rest[..i]);
                out.extend_from_slice(replace);
                rest = &after[end + 1..];
            }
            _ => {
                out.extend_from_slice(&rest[..=i]);
                rest = &rest[i + 1..];
            }
        }
    }
    out.extend_from_slice(rest);
    out
}

/// `is_callable($controller, true) && is_string($controller[0])` for an
/// array: `$controller[0].'::'.$controller[1]`.
pub(crate) fn array_controller(controller: &Value) -> Option<PhpString> {
    let Value::Array(array) = controller else {
        return None;
    };
    if array.len() != 2 {
        return None;
    }
    let class = array.get(&Key::Int(0))?;
    let method = array.get(&Key::Int(1))?;
    match (class, method) {
        (Value::String(class), Value::String(method)) => Some(PhpString::from(
            [class.as_bytes(), b"::", method.as_bytes()].concat(),
        )),
        _ => None,
    }
}

impl ValueResolverInterface for ServiceValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        let controller = request.with(|r| r.attributes().get("_controller", Value::Null));

        let controller = match (&controller, array_controller(&controller)) {
            (_, Some(controller)) => controller,
            (Value::String(s), None) if !s.as_bytes().is_empty() => s.clone(),
            _ => return Ok(Vec::new()),
        };

        let mut controller = controller.as_bytes().to_vec();
        if controller.first() == Some(&b'\\') {
            let start = controller.iter().take_while(|&&b| b == b'\\').count();
            controller.drain(..start);
        }
        let mut controller = String::from_utf8_lossy(&controller).into_owned();

        if !self.container.has(controller.as_bytes())
            && let Some(i) = controller.rfind(':')
        {
            controller = format!(
                "{}{}",
                &controller[..i],
                controller[i..].to_ascii_lowercase()
            );
        }

        let name = argument.get_name();
        if !self.container.has(controller.as_bytes()) {
            return Ok(Vec::new());
        }
        let locator = self.locator(&controller)?;
        if !locator_has(&locator, name)? {
            return Ok(Vec::new());
        }

        let locator = self.locator(&controller)?;
        match locator_get(&locator, name) {
            Ok(value) => Ok(vec![value]),
            Err(e) if e.runtime => {
                let what = format!("argument ${name}");
                let original = e.message.as_bytes();
                let message = str_replace(
                    original,
                    format!("service \"{name}\"").as_bytes(),
                    what.as_bytes(),
                );
                let what = format!("{what} of \"{controller}()\"");
                let mut message = replace_locator_ids(&message, what.as_bytes());

                if original == message.as_slice() {
                    let mut prefixed = format!("Cannot resolve {what}: ").into_bytes();
                    prefixed.extend_from_slice(&message);
                    message = prefixed;
                }

                Err(PhpException::new(
                    PhpClass::NearMissValueResolverException,
                    PhpString::from(message),
                )
                .with_code(e.code)
                .with_previous(e.throwable)
                .throwable())
            }
            Err(e) => Err(e.throwable),
        }
    }
}
