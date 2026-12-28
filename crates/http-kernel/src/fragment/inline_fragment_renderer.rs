//! Port of Symfony\Component\HttpKernel\Fragment\InlineFragmentRenderer.php:
//! renders a fragment by handling a sub-request of the current request
//! with the kernel; with `ignore_errors`, a failure dispatches
//! `kernel.exception` (for logging) and gives an empty response, and
//! `alt` is a URI to render instead.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Fragment/InlineFragmentRenderer.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_log::{LoggerInterface, context};
use symfony_event_dispatcher::ContractsEventDispatcherInterface;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::php::with_output;
use symfony_http_foundation::request::{Content, Create, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

use super::{FragmentRendererInterface, FragmentUri, RoutableFragmentRenderer};
use crate::controller::ResponseHandle;
use crate::error_listener::basename;
use crate::event::ExceptionEvent;
use crate::exception::{Throwable, class_of, from_box, instance_of, message_of};
use crate::http_cache::sub_request_handler;
use crate::http_kernel::{HttpKernelInterface, KernelEvents, KernelRef};
use crate::throwable_object::{ErrorView, throwable_value};

/// `Symfony\Component\HttpKernel\Fragment\InlineFragmentRenderer`.
pub struct InlineFragmentRenderer {
    routable: RoutableFragmentRenderer,
    kernel: KernelRef,
    dispatcher: Option<Arc<dyn ContractsEventDispatcherInterface>>,
    logger: Option<Arc<dyn LoggerInterface>>,
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

/// `isset($options[$key]) && $options[$key]`.
fn option_is_truthy(options: &PhpArray, key: &str) -> bool {
    options.get(&Key::from(key)).is_some_and(Value::is_truthy)
}

/// `implode(', ', $values)`.
fn implode(values: &[Option<PhpString>]) -> PhpString {
    let mut out = Vec::new();
    for (i, value) in values.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(b", ");
        }
        if let Some(value) = value {
            out.extend_from_slice(value.as_bytes());
        }
    }
    PhpString::from(out)
}

/// The warning for an exception whose fragment has an `alt` URI.
fn log_exception(logger: &Arc<dyn LoggerInterface>, fragment: &PhpString, e: &Throwable) {
    let view = ErrorView(e.as_ref());
    let message = format!(
        "Exception thrown when rendering the \"{}\" fragment, using its \"alt\" URI instead ({}: {} at {} line {})",
        fragment.to_string_lossy(),
        class_of(e.as_ref()),
        message_of(e.as_ref()).to_string_lossy(),
        basename(&symfony_error_handler::Throwable::file(&view)),
        symfony_error_handler::Throwable::line(&view),
    );
    // the message quotes the one of the exception: a "{exception}" in it must not expand to the context below
    logger.warning(
        &message.replace("{exception}", "{ exception }"),
        context([("exception", throwable_value(e))]),
    );
}

impl InlineFragmentRenderer {
    /// `new InlineFragmentRenderer($kernel, $dispatcher)`.
    pub fn new(
        kernel: KernelRef,
        dispatcher: Option<Arc<dyn ContractsEventDispatcherInterface>>,
    ) -> Self {
        Self {
            routable: RoutableFragmentRenderer::default(),
            kernel,
            dispatcher,
            logger: None,
        }
    }

    /// With the constructor's `$logger`, which gets the exception of a
    /// fragment before its `alt` URI is rendered.
    #[must_use]
    pub fn with_logger(mut self, logger: Option<Arc<dyn LoggerInterface>>) -> Self {
        self.logger = logger;
        self
    }

    /// `setFragmentPath($path)`.
    pub fn set_fragment_path(&self, path: impl Into<PhpString>) {
        self.routable.set_fragment_path(path);
    }

    /// `createSubRequest($uri, $request)`: a GET of the URI with the
    /// request's cookies, server values and headers (but no conditional
    /// ones), session, format, non-default locale, `_stateless` and
    /// `_check_controller_is_allowed`.
    #[expect(clippy::unused_self, reason = "a protected method subclasses override")]
    pub fn create_sub_request(
        &self,
        uri: &[u8],
        request: &RequestHandle,
    ) -> Result<RequestHandle, Throwable> {
        request.with_mut(|request| {
            let cookies = request.cookies().all().clone();
            let mut server = request.server().all().clone();

            // Request::create() derives headers from $server, so headers set on the request must be copied there
            for (key, value) in request.headers().all().iter() {
                let name = match key {
                    Key::Int(i) => i.to_string().into_bytes(),
                    Key::Str(s) => s.as_bytes().to_vec(),
                };
                let name: Vec<u8> = name
                    .iter()
                    .map(|&b| {
                        if b == b'-' {
                            b'_'
                        } else {
                            b.to_ascii_uppercase()
                        }
                    })
                    .collect();
                let value = Value::String(implode(value));
                if [&b"CONTENT_TYPE"[..], b"CONTENT_LENGTH", b"CONTENT_MD5"]
                    .contains(&name.as_slice())
                {
                    server.insert(PhpString::from(name), value);
                } else {
                    server.insert(PhpString::from([&b"HTTP_"[..], &name].concat()), value);
                }
            }

            server.remove(&Key::from("HTTP_IF_MODIFIED_SINCE"));
            server.remove(&Key::from("HTTP_IF_NONE_MATCH"));

            let mut sub_request = Request::create_with(
                uri,
                Create {
                    method: Some(PhpString::from("get")),
                    cookies,
                    server,
                    // an empty content keeps the sub-request from reading the body of the main request from php://input
                    content: Content::String(PhpString::default()),
                    ..Create::default()
                },
            )
            .map_err(foundation)?;

            sub_request.share_session(request);

            if request.attributes().has("_format") {
                let format = request.attributes().get("_format", Value::Null);
                sub_request.attributes_mut().set("_format", format);
            }
            if request.get_default_locale() != request.get_locale() {
                sub_request.set_locale(request.get_locale());
            }
            for key in ["_stateless", "_check_controller_is_allowed"] {
                if request.attributes().has(key) {
                    let value = request.attributes().get(key, Value::Null);
                    sub_request.attributes_mut().set(key, value);
                }
            }

            Ok(RequestHandle::new(sub_request))
        })
    }

    fn render_options(
        &self,
        uri: FragmentUri,
        request: &RequestHandle,
        mut options: PhpArray,
    ) -> Result<ResponseHandle, Throwable> {
        let (uri, reference) = match uri {
            FragmentUri::Uri(uri) => (uri, None),
            FragmentUri::Controller(mut reference) => {
                // Remove attributes from the generated URI because if not, the Symfony
                // routing system will use them to populate the Request attributes. We don't
                // want that as we want to preserve objects (so we manually set Request attributes
                // below instead)
                let attributes = std::mem::take(&mut reference.attributes);

                // The request format and locale might have been overridden by the user
                for key in ["_format", "_locale"] {
                    if let Some(value) = attributes.get(&Key::from(key)).filter(|v| !v.is_null()) {
                        reference.attributes.insert(key, value.clone());
                    }
                }

                let uri =
                    self.routable
                        .generate_fragment_uri(&mut reference, request, false, false)?;

                // array_merge($attributes, $reference->attributes)
                let mut merged = attributes;
                for (key, value) in reference.attributes.iter() {
                    match key {
                        Key::Int(_) => {
                            merged.push(value.clone()).map_err(|_| {
                                crate::exception::PhpException::new(
                                    crate::exception::PhpClass::Error,
                                    "Cannot add element to the array as the next element is already occupied",
                                )
                                .throwable()
                            })?;
                        }
                        Key::Str(_) => {
                            merged.insert(key.clone(), value.clone());
                        }
                    }
                }
                reference.attributes = merged;
                (uri, Some(reference))
            }
        };

        let sub_request = self.create_sub_request(uri.as_bytes(), request)?;

        // override Request attributes as they can be objects (which are not supported by the generated URI)
        if let Some(reference) = &reference {
            sub_request.with_mut(|r| r.attributes_mut().add(reference.attributes.clone()));
        }

        let level = with_output(|o| i64::try_from(o.buffers.len()).unwrap_or(i64::MAX));
        let e = match sub_request_handler::handle(
            self.kernel.as_ref(),
            &sub_request,
            <dyn HttpKernelInterface>::SUB_REQUEST,
            false,
        ) {
            Ok(response) => return Ok(response),
            // `catch (\Exception $e)`: an \Error goes through.
            Err(e) if !instance_of(e.as_ref(), "Exception") => return Err(e),
            Err(e) => e,
        };

        // we dispatch the exception event to trigger the logging
        // the response that comes back is ignored
        if option_is_truthy(&options, "ignore_errors")
            && let Some(dispatcher) = &self.dispatcher
        {
            let mut event = ExceptionEvent::new(
                Arc::clone(&self.kernel),
                request.clone(),
                <dyn HttpKernelInterface>::SUB_REQUEST,
                e.clone(),
                false,
                None,
            );
            dispatcher
                .dispatch(&mut event, Some(KernelEvents::EXCEPTION))
                .map_err(from_box)?;
        } else if options
            .get(&Key::from("alt"))
            .is_some_and(|alt| !alt.is_null())
            && let Some(logger) = &self.logger
        {
            let fragment = reference
                .as_ref()
                .map_or(&uri, |reference| &reference.controller);
            log_exception(logger, fragment, &e);
        }

        // let's clean up the output buffers that were created by the sub-request
        Response::close_output_buffers(level, false);

        if let Some(alt) = options
            .get(&Key::from("alt"))
            .filter(|v| !v.is_null())
            .cloned()
        {
            options.remove(&Key::from("alt"));
            let alt = match crate::controller_reference::ControllerReference::of(&alt) {
                Some(reference) => FragmentUri::Controller(reference),
                None => FragmentUri::Uri(super::php_string(&alt)?),
            };
            return self.render_options(alt, request, options);
        }

        if !option_is_truthy(&options, "ignore_errors") {
            return Err(e);
        }

        Response::new(None::<PhpString>, 200, ResponseHeaderBag::empty())
            .map(ResponseHandle::new)
            .map_err(foundation)
    }
}

impl FragmentRendererInterface for InlineFragmentRenderer {
    fn render(
        &self,
        uri: FragmentUri,
        request: &RequestHandle,
        options: &PhpArray,
    ) -> Result<ResponseHandle, Throwable> {
        self.render_options(uri, request, options.clone())
    }

    fn get_name(&self) -> PhpString {
        PhpString::from("inline")
    }

    fn set_fragment_path(&self, path: PhpString) -> bool {
        Self::set_fragment_path(self, path);
        true
    }
}
