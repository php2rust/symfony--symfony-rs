//! Port of Symfony\Bundle\TwigBundle\Controller\TemplateController.php:
//! renders a template, with optional cache headers, status and headers.
//! `__invoke()` and `templateAction()` are one method here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle Controller/TemplateController.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::service_object::call_method;
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::Parameter;
use symfony_http_kernel::controller_resolver::Class;
use symfony_http_kernel::controller_services::{
    self, Action, ControllerObject, array, class, given, int, optional, string,
};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::services::argument;

/// `TemplateController::class`.
pub const CLASS: &str = "Symfony\\Bundle\\TwigBundle\\Controller\\TemplateController";

/// What `templateAction()` takes after the template.
#[derive(Debug, Clone)]
pub struct TemplateOptions {
    /// `$maxAge`.
    pub max_age: Option<i64>,
    /// `$sharedAge`.
    pub shared_age: Option<i64>,
    /// `$private`.
    pub private: Option<bool>,
    /// `$context`.
    pub context: PhpArray,
    /// `$statusCode`.
    pub status_code: i64,
    /// `$headers`: name, then a string or a list of strings.
    pub headers: PhpArray,
}

impl Default for TemplateOptions {
    fn default() -> Self {
        Self {
            max_age: None,
            shared_age: None,
            private: None,
            context: PhpArray::new(),
            status_code: 200,
            headers: PhpArray::new(),
        }
    }
}

/// `TemplateController`: the `twig` service, if any.
#[derive(Debug, Clone, Default)]
pub struct TemplateController {
    twig: Option<Value>,
}

/// A header value of `$headers`.
fn header_values(value: &Value) -> HeaderValues {
    match value {
        Value::Array(values) => {
            HeaderValues::Many(values.values().map(Value::to_php_string).collect())
        }
        Value::Null => HeaderValues::One(None),
        value => HeaderValues::One(value.to_php_string()),
    }
}

impl TemplateController {
    /// `new TemplateController($twig)`.
    #[must_use]
    pub const fn new(twig: Option<Value>) -> Self {
        Self { twig }
    }

    /// `templateAction($template, ...)` and `__invoke()`.
    ///
    /// # Errors
    ///
    /// `\LogicException` without Twig; what Twig throws.
    pub fn template_action(
        &self,
        template: &str,
        options: TemplateOptions,
    ) -> Result<Response, Throwable> {
        let Some(twig) = &self.twig else {
            return Err(PhpException::new(PhpClass::LogicException, "You cannot use the TemplateController if the Twig Bundle is not available. Try running \"composer require symfony/twig-bundle\".").throwable());
        };

        let content = call_method(
            twig,
            "render",
            &[
                Value::String(PhpString::from(template)),
                Value::Array(options.context),
            ],
        )
        .map_err(|error| Arc::new(error) as Throwable)?;
        let mut response = Response::new(
            Some(content.to_php_string().unwrap_or_default()),
            options.status_code,
            ResponseHeaderBag::empty(),
        )
        .map_err(thrown)?;

        if let Some(max_age) = options.max_age.filter(|age| *age != 0) {
            response.set_max_age(max_age).map_err(thrown)?;
        }

        if let Some(shared_age) = options.shared_age {
            response.set_shared_max_age(shared_age).map_err(thrown)?;
        }

        if options.private == Some(true) {
            response.set_private().map_err(thrown)?;
        } else if options.private == Some(false)
            || (options.private.is_none()
                && (options.max_age.is_some() || options.shared_age.is_some()))
        {
            response.set_public().map_err(thrown)?;
        }

        for (key, value) in options.headers.iter() {
            response
                .headers_mut()
                .set(&key.bytes(), header_values(value), true)
                .map_err(thrown)?;
        }

        Ok(response)
    }
}

/// An HTTP foundation error as the exception PHP throws.
fn thrown(error: impl std::error::Error + Send + Sync + 'static) -> Throwable {
    Arc::new(error)
}

/// The class with its two actions, for the controller resolver.
fn template_class() -> Class {
    let actions = ["templateAction", "__invoke"].map(|name| Action {
        name,
        parameters: vec![
            Parameter::new("template").typed("string"),
            optional("maxAge", "int"),
            optional("sharedAge", "int"),
            optional("private", "bool"),
            Parameter::new("context")
                .typed("array")
                .with_default(PhpArray::new().into()),
            Parameter::new("statusCode")
                .typed("int")
                .with_default(Value::Int(200)),
            Parameter::new("headers")
                .typed("array")
                .with_default(PhpArray::new().into()),
        ],
        run: |controller: &TemplateController, arguments| {
            let options = TemplateOptions {
                max_age: int(arguments, 1),
                shared_age: int(arguments, 2),
                private: given(arguments, 3).map(Value::is_truthy),
                context: array(arguments, 4),
                status_code: int(arguments, 5).unwrap_or(200),
                headers: array(arguments, 6),
            };
            controller.template_action(&string(arguments, 0).unwrap_or_default(), options)
        },
    });
    class(CLASS, actions.into())
}

/// Declares to `registry` the constructor of the controller, and installs
/// its class for the controller resolver.
pub fn register_classes(registry: &mut ClassRegistry) {
    controller_services::install(CLASS, template_class);
    let metadata = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|arguments| {
            let twig = Some(argument(arguments, 0, "twig")).filter(|twig| !twig.is_null());
            Ok(Value::new_object(ControllerObject {
                class: CLASS,
                controller: TemplateController::new(twig),
            }))
        });
    registry.add_class(metadata);
}
