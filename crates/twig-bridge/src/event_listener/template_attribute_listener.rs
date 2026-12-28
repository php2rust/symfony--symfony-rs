//! Port of Symfony\Bridge\Twig\EventListener\TemplateAttributeListener.php:
//! renders the result of a controller that has a `#[Template]` attribute.
//!
//! The listener renders through a [`TemplateRenderer`] (the methods of
//! `Twig\Environment` it calls), which [`EnvironmentObject`] implements;
//! tests give a mock, as upstream's do.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge EventListener/TemplateAttributeListener.php

use std::fmt;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, Thrown, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_form::form_interface::form_of;
use symfony_form::form_view::view_object;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::{self, CallbackOrChunks};
use symfony_http_kernel::controller_attribute_event::{
    AttributeKernelEvent, ControllerAttributeEvent,
};
use symfony_http_kernel::event::{ControllerArgumentsMetadata, ViewEvent};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::http_kernel::KernelEvents;

use crate::attribute::template::{CLASS as TEMPLATE, Template, TemplateObject};
use crate::service::{self, EnvironmentObject};

/// `TemplateAttributeListener::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\EventListener\\TemplateAttributeListener";

/// The methods of `Twig\Environment` the listener calls.
pub trait TemplateRenderer: Send + Sync {
    /// `render($name, $context)`.
    ///
    /// # Errors
    ///
    /// What loading or rendering the template throws.
    fn render(&self, name: &str, context: PhpArray) -> Result<Vec<u8>, twig::Error>;

    /// `load($name)->renderBlock($block, $context)`.
    ///
    /// # Errors
    ///
    /// What loading or rendering the template throws.
    fn render_block(
        &self,
        name: &str,
        block: &str,
        context: PhpArray,
    ) -> Result<Vec<u8>, twig::Error>;

    /// `display($name, $context)`: the output is echoed.
    ///
    /// # Errors
    ///
    /// What loading or rendering the template throws.
    fn display(&self, name: &str, context: PhpArray) -> Result<(), twig::Error> {
        streamed_response::echo(self.render(name, context)?);
        Ok(())
    }

    /// `load($name)->displayBlock($block, $context)`: the output is
    /// echoed.
    ///
    /// # Errors
    ///
    /// What loading or rendering the template throws.
    fn display_block(&self, name: &str, block: &str, context: PhpArray) -> Result<(), twig::Error> {
        streamed_response::echo(self.render_block(name, block, context)?);
        Ok(())
    }
}

impl TemplateRenderer for EnvironmentObject {
    fn render(&self, name: &str, context: PhpArray) -> Result<Vec<u8>, twig::Error> {
        Self::render(self, name.as_bytes(), context)
    }

    fn render_block(
        &self,
        name: &str,
        block: &str,
        context: PhpArray,
    ) -> Result<Vec<u8>, twig::Error> {
        self.with_environment(|environment| {
            environment
                .load(name.as_bytes())?
                .render_block(environment, block.as_bytes(), context)
        })
    }
}

/// A Twig error as a kernel throwable.
fn twig_throwable(error: &twig::Error) -> Throwable {
    Arc::new(service::thrown(error))
}

/// `class TemplateAttributeListener implements EventSubscriberInterface`.
#[derive(Clone)]
pub struct TemplateAttributeListener {
    twig: Arc<dyn TemplateRenderer>,
}

impl fmt::Debug for TemplateAttributeListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TemplateAttributeListener")
            .finish_non_exhaustive()
    }
}

impl TemplateAttributeListener {
    /// `new TemplateAttributeListener($twig)`.
    #[must_use]
    pub fn new(twig: Arc<dyn TemplateRenderer>) -> Self {
        Self { twig }
    }

    /// `onKernelControllerAttribute($event)`.
    ///
    /// # Errors
    ///
    /// What [`Self::on_kernel_view`] throws.
    pub fn on_kernel_controller_attribute(
        &self,
        event: &mut ControllerAttributeEvent,
    ) -> Result<(), Throwable> {
        let attribute = event.attribute.clone();
        let AttributeKernelEvent::View(kernel_event) = &mut event.kernel_event else {
            return Ok(());
        };

        kernel_event.get_request().with_mut(|request| {
            let attributes = request.attributes_mut();
            if !attributes.has("_template") {
                attributes.set("_template", attribute);
            }
        });

        self.on_kernel_view(kernel_event)
    }

    /// `onKernelView($event)`.
    ///
    /// # Errors
    ///
    /// What rendering the template throws, and what a form throws.
    pub fn on_kernel_view(&self, event: &mut ViewEvent) -> Result<(), Throwable> {
        let parameters = match event.get_controller_result() {
            Value::Null => None,
            Value::Array(parameters) => Some(parameters.clone()),
            _ => return Ok(()),
        };
        let attribute = event
            .get_request()
            .with(|request| request.attributes().get("_template", Value::Null));

        let attribute = match TemplateObject::of(&attribute) {
            Some(attribute) => attribute.clone(),
            None => match event.controller_metadata.as_ref().and_then(first_template) {
                Some(attribute) => attribute,
                None => return Ok(()),
            },
        };

        let mut parameters = match parameters {
            Some(parameters) => parameters,
            None => resolve_parameters(
                event.controller_metadata.as_ref(),
                attribute.vars.as_deref(),
            ),
        };
        let mut status = 200;

        let keys: Vec<Key> = parameters.keys().cloned().collect();
        for key in keys {
            let Some(form) = parameters.get(&key).and_then(form_of) else {
                continue;
            };
            if form.is_submitted() && !form.is_valid().map_err(|e| form_throwable(&e))? {
                status = 422;
            }
            let view = form.create_view(None).map_err(|e| form_throwable(&e))?;
            parameters.insert(key, view_object(&view));
        }

        let response = if attribute.stream {
            let twig = Arc::clone(&self.twig);
            let callback: streamed_response::Callback = Arc::new(move || {
                let result = match &attribute.block {
                    Some(block) => {
                        twig.display_block(&attribute.template, block, parameters.clone())
                    }
                    None => twig.display(&attribute.template, parameters.clone()),
                };
                result.map_err(|e| twig_throwable(&e))
            });
            streamed_response::new(
                CallbackOrChunks::Callback(callback),
                status,
                ResponseHeaderBag::empty(),
            )
        } else {
            let content = match &attribute.block {
                Some(block) => self
                    .twig
                    .render_block(&attribute.template, block, parameters),
                None => self.twig.render(&attribute.template, parameters),
            }
            .map_err(|e| twig_throwable(&e))?;
            Response::new(Some(content), status, ResponseHeaderBag::empty())
        }
        .map_err(|e| -> Throwable { Arc::new(e) })?;

        event.set_response(Handle::new(response));
        Ok(())
    }

    /// `getSubscribedEvents()`: the event and the method.
    #[must_use]
    pub fn get_subscribed_events() -> Vec<(String, &'static str)> {
        vec![(
            format!("{}.{TEMPLATE}", KernelEvents::VIEW),
            "onKernelControllerAttribute",
        )]
    }
}

/// `KernelEvents::VIEW.'.'.Template::class`.
static VIEW_EVENT: LazyLock<String> =
    LazyLock::new(|| format!("{}.{TEMPLATE}", KernelEvents::VIEW));

fn type_error(method: &str, class: &str) -> Throwable {
    let message = format!("{CLASS}::{method}(): Argument #1 ($event) must be of type {class}");
    PhpException::new(PhpClass::TypeError, message).throwable()
}

impl Callable for TemplateAttributeListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        let result = match method {
            "onKernelControllerAttribute" => match event.downcast_mut::<ControllerAttributeEvent>()
            {
                Some(event) => self.on_kernel_controller_attribute(event),
                None => Err(type_error(method, ControllerAttributeEvent::CLASS)),
            },
            "onKernelView" => match event.downcast_mut::<ViewEvent>() {
                Some(event) => self.on_kernel_view(event),
                None => Err(type_error(
                    method,
                    "Symfony\\Component\\HttpKernel\\Event\\ViewEvent",
                )),
            },
            other => return Err(UndefinedMethod::error(CLASS, other)),
        };
        result.map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
    }
}

impl EventSubscriber for TemplateAttributeListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(
            VIEW_EVENT.as_str(),
            Subscription::Method("onKernelControllerAttribute"),
        )]
    }
}

/// A form error as a kernel throwable.
fn form_throwable(error: &symfony_form::exception::Error) -> Throwable {
    let thrown: Thrown = error.to_thrown();
    Arc::new(thrown)
}

/// `$event->controllerMetadata?->getAttributes(Template::class)[0] ??
/// null`.
fn first_template(metadata: &ControllerArgumentsMetadata) -> Option<Template> {
    let attributes = metadata.get_attributes(Some(TEMPLATE));
    attributes
        .get(&Key::Int(0))
        .and_then(TemplateObject::of)
        .cloned()
}

/// `resolveParameters($controllerMetadata, $vars)`.
fn resolve_parameters(
    metadata: Option<&ControllerArgumentsMetadata>,
    vars: Option<&[String]>,
) -> PhpArray {
    if vars.is_some_and(<[String]>::is_empty) {
        return PhpArray::new();
    }

    let parameters = metadata.map_or_else(
        PhpArray::new,
        ControllerArgumentsMetadata::get_named_arguments,
    );

    match vars {
        // array_intersect_key($parameters, array_flip($vars))
        Some(vars) => {
            let mut intersected = PhpArray::new();
            for (key, value) in parameters.iter() {
                if vars
                    .iter()
                    .any(|var| Key::from_bytes(var.as_bytes()) == *key)
                {
                    intersected.insert(key.clone(), value.clone());
                }
            }
            intersected
        }
        None => parameters,
    }
}
