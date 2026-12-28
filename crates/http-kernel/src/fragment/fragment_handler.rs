//! Port of Symfony\Component\HttpKernel\Fragment\FragmentHandler.php and
//! DependencyInjection\LazyLoadingFragmentHandler.php: renders a fragment
//! with the renderer of a name, for the current request, and gives its
//! content; the lazy handler takes a renderer from the container the
//! first time its name is used.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Fragment/FragmentHandler.php DependencyInjection/LazyLoadingFragmentHandler.php

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_container::ContainerInterface;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::{event_stream_response, streamed_json_response, streamed_response};

use super::{FragmentRendererInterface, FragmentRendererObject, FragmentUri};
use crate::controller::ResponseHandle;
use crate::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};

/// `Symfony\Component\HttpKernel\Fragment\FragmentHandler`, or with a
/// container, `LazyLoadingFragmentHandler`.
pub struct FragmentHandler {
    request_stack: RequestStack,
    renderers: Mutex<HashMap<PhpString, Arc<dyn FragmentRendererInterface>>>,
    debug: bool,
    /// `LazyLoadingFragmentHandler`'s container and the names it has
    /// taken renderers for.
    lazy: Option<Lazy>,
}

/// `LazyLoadingFragmentHandler`'s `$container` and `$initialized`.
type Lazy = (Arc<dyn ContainerInterface>, Mutex<HashSet<PhpString>>);

impl fmt::Debug for FragmentHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let renderers = self
            .renderers
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut names: Vec<&PhpString> = renderers.keys().collect();
        names.sort();
        f.debug_struct("FragmentHandler")
            .field("renderers", &names)
            .field("debug", &self.debug)
            .field("lazy", &self.lazy.is_some())
            .finish_non_exhaustive()
    }
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

impl FragmentHandler {
    /// `new FragmentHandler($requestStack, $renderers, $debug)`.
    pub fn new(
        request_stack: RequestStack,
        renderers: Vec<Arc<dyn FragmentRendererInterface>>,
        debug: bool,
    ) -> Self {
        let handler = Self {
            request_stack,
            renderers: Mutex::default(),
            debug,
            lazy: None,
        };
        for renderer in renderers {
            handler.add_renderer(renderer);
        }
        handler
    }

    /// `new LazyLoadingFragmentHandler($container, $requestStack, $debug)`.
    pub fn lazy_loading(
        container: Arc<dyn ContainerInterface>,
        request_stack: RequestStack,
        debug: bool,
    ) -> Self {
        Self {
            lazy: Some((container, Mutex::default())),
            ..Self::new(request_stack, Vec::new(), debug)
        }
    }

    /// `addRenderer($renderer)`: by its name, replacing one of that name.
    pub fn add_renderer(&self, renderer: Arc<dyn FragmentRendererInterface>) {
        self.renderers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(renderer.get_name(), renderer);
    }

    /// `LazyLoadingFragmentHandler::render()`'s first step: the container's
    /// service of the renderer's name, added once.
    fn load(&self, renderer: &str) -> Result<(), Throwable> {
        let Some((container, initialized)) = &self.lazy else {
            return Ok(());
        };
        let name = PhpString::from(renderer);
        if initialized
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(&name)
            || !container.has(renderer.as_bytes())
        {
            return Ok(());
        }
        let service = container.get(renderer.as_bytes())?;
        let service = FragmentRendererObject::of(&service).ok_or_else(|| {
            PhpException::new(
                PhpClass::TypeError,
                format!(
                    "Symfony\\Component\\HttpKernel\\Fragment\\FragmentHandler::addRenderer(): Argument #1 ($renderer) must be of type Symfony\\Component\\HttpKernel\\Fragment\\FragmentRendererInterface, {} given",
                    service.debug_type()
                ),
            )
            .throwable()
        })?;
        self.add_renderer(service);
        initialized
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name);
        Ok(())
    }

    /// `render($uri, $renderer, $options)`: the content, or `None` for a
    /// streamed response, which is sent. `ignore_errors` defaults to
    /// `!debug`.
    pub fn render(
        &self,
        uri: FragmentUri,
        renderer: &str,
        mut options: PhpArray,
    ) -> Result<Option<PhpString>, Throwable> {
        self.load(renderer)?;

        if options
            .get(&Key::from("ignore_errors"))
            .is_none_or(Value::is_null)
        {
            options.insert("ignore_errors", Value::Bool(!self.debug));
        }

        let found = self
            .renderers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(renderer.as_bytes())
            .cloned();
        let Some(found) = found else {
            return Err(PhpException::new(
                PhpClass::InvalidArgumentException,
                format!("The \"{renderer}\" renderer does not exist."),
            )
            .throwable());
        };

        let Some(request) = self.request_stack.get_current_request() else {
            return Err(PhpException::new(
                PhpClass::LogicException,
                "Rendering a fragment can only be done when handling a Request.",
            )
            .throwable());
        };

        let response = found.render(uri, &request, &options)?;
        self.deliver(&response)
    }

    /// `deliver($response)`.
    fn deliver(&self, response: &ResponseHandle) -> Result<Option<PhpString>, Throwable> {
        let (successful, status_code, class) =
            response.with(|r| (r.is_successful(), r.get_status_code(), r.class()));
        if !successful {
            let uri = self
                .request_stack
                .get_current_request()
                .map(|r| r.with_mut(symfony_http_foundation::request::Request::get_uri))
                .transpose()
                .map_err(foundation)?
                .unwrap_or_default();
            let previous: Throwable =
                Arc::new(HttpException::new(status_code, HttpArgs::default()));
            return Err(PhpException::new(
                PhpClass::RuntimeException,
                format!(
                    "Error when rendering \"{}\" (Status code is {status_code}).",
                    uri.to_string_lossy()
                ),
            )
            .with_previous(previous)
            .throwable());
        }

        let streamed = [
            streamed_response::CLASS,
            streamed_json_response::CLASS,
            event_stream_response::CLASS,
        ]
        .contains(&class);
        if !streamed {
            return Ok(response.with(|r| r.get_content().cloned()));
        }

        response.with_mut(|r| r.send_content().map(|_| ()))?;
        Ok(None)
    }
}

/// `fragment.handler` as a PHP object: `render($uri, $renderer =
/// 'inline', $options = [])`.
#[derive(Debug)]
pub struct FragmentHandlerObject {
    class: String,
    handler: Arc<FragmentHandler>,
}

impl FragmentHandlerObject {
    /// The handler as a PHP value of class `class`.
    pub fn value(class: impl Into<String>, handler: Arc<FragmentHandler>) -> Value {
        Value::Object(Arc::new(Self {
            class: class.into(),
            handler,
        }))
    }

    /// The handler a PHP value holds, if it is one.
    pub fn of(value: &Value) -> Option<Arc<FragmentHandler>> {
        match value {
            Value::Object(o) => o.downcast_ref::<Self>().map(|h| Arc::clone(&h.handler)),
            _ => None,
        }
    }
}

impl php2rs_compatibility_tools::value::value::PhpObject for FragmentHandlerObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(&self.class)
            || class
                .eq_ignore_ascii_case("Symfony\\Component\\HttpKernel\\Fragment\\FragmentHandler")
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        if !name.eq_ignore_ascii_case("render") {
            return None;
        }
        let uri = arguments.first().cloned().unwrap_or_default();
        let uri = match crate::controller_reference::ControllerReference::of(&uri) {
            Some(reference) => FragmentUri::Controller(reference),
            None => FragmentUri::Uri(uri.to_php_string().unwrap_or_default()),
        };
        let renderer = arguments
            .get(1)
            .and_then(Value::to_php_string)
            .map_or_else(|| "inline".to_owned(), |r| r.to_string_lossy().into_owned());
        let options = match arguments.get(2) {
            Some(Value::Array(options)) => options.clone(),
            _ => PhpArray::new(),
        };
        Some(
            self.handler
                .render(uri, &renderer, options)
                .map(|content| content.map_or(Value::Null, Value::String))
                .map_err(|e| crate::exception::to_thrown(&*e)),
        )
    }
}
