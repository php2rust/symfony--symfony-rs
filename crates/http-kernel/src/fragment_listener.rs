//! Port of Symfony\Component\HttpKernel\EventListener\FragmentListener.php:
//! handles the requests to the fragment path (`/_fragment`): a main
//! request must be safe and signed; the `_path` query parameter becomes
//! the request's attributes and route parameters.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel EventListener/FragmentListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::url::rawurldecode;
use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::uri_signer::UriSigner;

use crate::event::RequestEvent;
use crate::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};
use crate::fragment::LazyUriSigner;
use crate::http_kernel::KernelEvents;

/// `Symfony\Component\HttpKernel\EventListener\FragmentListener`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\EventListener\\FragmentListener";

/// `FragmentListener`.
#[derive(Debug, Clone)]
pub struct FragmentListener {
    signer: LazyUriSigner,
    fragment_path: String,
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

impl FragmentListener {
    /// `new FragmentListener($signer, $fragmentPath)`; `None` is
    /// `/_fragment`.
    pub fn new(signer: Arc<UriSigner>, fragment_path: Option<&str>) -> Self {
        Self::with_lazy_signer(LazyUriSigner::ready(signer), fragment_path)
    }

    /// [`Self::new`] with a signer that a lazy service gives at its first
    /// use.
    pub fn with_lazy_signer(signer: LazyUriSigner, fragment_path: Option<&str>) -> Self {
        Self {
            signer,
            fragment_path: fragment_path.unwrap_or("/_fragment").to_owned(),
        }
    }

    /// `onKernelRequest($event)`: fixes request attributes when the path is
    /// `/_fragment`.
    ///
    /// # Errors
    ///
    /// `AccessDeniedHttpException` for a main request that is not safe or
    /// not signed; http-foundation's errors (a `_path` that is not a
    /// string).
    pub fn on_kernel_request(&self, event: &RequestEvent) -> Result<(), Throwable> {
        let request = event.get_request();
        let is_main_request = event.is_main_request();

        request.with_mut(|request| {
            let path_info = request.get_path_info().map_err(foundation)?;
            if self.fragment_path.as_bytes() != rawurldecode(path_info.as_bytes()).as_slice() {
                return Ok(());
            }

            if request.attributes().has("_controller") {
                // Is a sub-request: no need to parse _path but it should still be removed from query parameters as below.
                request.query_mut().remove("_path");

                return Ok(());
            }

            if is_main_request {
                self.validate_request(request)?;
            }

            let path = request
                .query()
                .get("_path", Value::string(""))
                .map_err(foundation)?;
            let mut attributes = parse_str(path.to_php_string().unwrap_or_default().as_bytes());
            attributes.insert("_check_controller_is_allowed", Value::Bool(true));
            request.attributes_mut().add(attributes.clone());
            let mut route_params = match request
                .attributes()
                .get("_route_params", Value::Array(PhpArray::new()))
            {
                Value::Array(params) => params,
                _ => PhpArray::new(),
            };
            for (key, value) in attributes.iter() {
                route_params.insert(key.clone(), value.clone());
            }
            request
                .attributes_mut()
                .set("_route_params", Value::Array(route_params));
            request.query_mut().remove("_path");
            Ok(())
        })
    }

    /// `validateRequest($request)`: a safe and signed request.
    fn validate_request(&self, request: &mut Request) -> Result<(), Throwable> {
        // is the Request safe?
        if !request.is_method_safe().map_err(foundation)? {
            return Err(HttpException::access_denied(HttpArgs::default()).throwable());
        }

        // is the Request signed?
        if self
            .signer
            .get()?
            .check_request(request, None)
            .map_err(foundation)?
        {
            return Ok(());
        }

        Err(HttpException::access_denied(HttpArgs::default()).throwable())
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![(
            KernelEvents::REQUEST,
            Subscription::Methods(vec![("onKernelRequest", 48)]),
        )]
    }
}

impl Callable for FragmentListener {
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
        match method {
            "onKernelRequest" => {
                let Some(event) = event.downcast_ref::<RequestEvent>() else {
                    return Err(Box::new(
                        PhpException::new(
                            PhpClass::TypeError,
                            format!(
                                "{CLASS}::onKernelRequest(): Argument #1 ($event) must be of type {}",
                                RequestEvent::CLASS
                            ),
                        )
                        .throwable(),
                    ));
                };
                self.on_kernel_request(event)
                    .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for FragmentListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
