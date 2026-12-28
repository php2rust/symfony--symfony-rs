//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver\NotTaggedControllerValueResolver.php:
//! an intuitive error when a controller argument cannot be resolved
//! because the controller is not registered as a service.
//!
//! The dependency injection `RuntimeException` it throws is that crate's
//! `Error::runtime()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver/NotTaggedControllerValueResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_container::ContainerInterface;
use symfony_dependency_injection::exception::Error as DiError;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::argument_resolver::ValueResolverInterface;
use crate::controller_metadata::ArgumentMetadata;
use crate::exception::Throwable;
use crate::service_value_resolver::array_controller;

/// `NotTaggedControllerValueResolver`.
#[derive(Clone)]
pub struct NotTaggedControllerValueResolver {
    container: Arc<dyn ContainerInterface>,
}

impl std::fmt::Debug for NotTaggedControllerValueResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NotTaggedControllerValueResolver")
            .finish_non_exhaustive()
    }
}

impl NotTaggedControllerValueResolver {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\NotTaggedControllerValueResolver";

    /// `new NotTaggedControllerValueResolver($container)`.
    pub fn new(container: Arc<dyn ContainerInterface>) -> Self {
        Self { container }
    }
}

impl ValueResolverInterface for NotTaggedControllerValueResolver {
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

        if !self.container.has(&controller) {
            controller = match controller.iter().rposition(|&b| b == b':') {
                Some(i) => {
                    let mut lowered = controller[..i].to_vec();
                    lowered.extend(controller[i..].iter().map(u8::to_ascii_lowercase));
                    lowered
                }
                None => [controller.as_slice(), b"::__invoke"].concat(),
            };
        }

        if self.container.has(&controller) {
            return Ok(Vec::new());
        }

        let what = format!(
            "argument ${} of \"{}()\"",
            argument.get_name(),
            String::from_utf8_lossy(&controller)
        );
        let message = format!(
            "Could not resolve {what}, maybe you forgot to register the controller as a service or missed tagging it with the \"controller.service_arguments\"?"
        );

        Err(Arc::new(DiError::runtime(message)))
    }
}
