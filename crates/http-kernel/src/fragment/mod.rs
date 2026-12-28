//! Port of Symfony\Component\HttpKernel\Fragment\FragmentRendererInterface.php
//! and RoutableFragmentRenderer.php: the renderers of a fragment (a URI,
//! or a controller to reach through the fragment path), and the handler
//! that picks one by name.
//!
//! A renderer gets the request as a [`RequestHandle`] (its getters cache)
//! and returns a [`ResponseHandle`]; what PHP throws is a [`Throwable`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Fragment/FragmentRendererInterface.php Fragment/RoutableFragmentRenderer.php

pub mod abstract_surrogate_fragment_renderer;
pub mod fragment_handler;
pub mod fragment_uri_generator;
pub mod hinclude_fragment_renderer;
pub mod inline_fragment_renderer;
pub mod lazy_uri_signer;

use std::sync::{Arc, Mutex, PoisonError};

pub use abstract_surrogate_fragment_renderer::{
    AbstractSurrogateFragmentRenderer, EsiFragmentRenderer, SsiFragmentRenderer,
};
pub use fragment_handler::{FragmentHandler, FragmentHandlerObject};
pub use fragment_uri_generator::{
    FragmentUriGenerator, FragmentUriGeneratorInterface, FragmentUriGeneratorObject,
};
pub use hinclude_fragment_renderer::{HIncludeFragmentRenderer, TemplateEngine};
pub use inline_fragment_renderer::InlineFragmentRenderer;
pub use lazy_uri_signer::LazyUriSigner;
use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_http_foundation::request_stack::RequestHandle;

use crate::controller::ResponseHandle;
use crate::controller_reference::ControllerReference;
use crate::exception::Throwable;

/// `string|ControllerReference $uri`.
#[derive(Debug, Clone, PartialEq)]
pub enum FragmentUri {
    /// A URI.
    Uri(PhpString),
    /// A controller, reached through the fragment path.
    Controller(ControllerReference),
}

impl From<&str> for FragmentUri {
    fn from(uri: &str) -> Self {
        Self::Uri(PhpString::from(uri))
    }
}

impl From<ControllerReference> for FragmentUri {
    fn from(reference: ControllerReference) -> Self {
        Self::Controller(reference)
    }
}

/// `FragmentRendererInterface`.
pub trait FragmentRendererInterface: Send + Sync {
    /// `render($uri, $request, $options)`.
    fn render(
        &self,
        uri: FragmentUri,
        request: &RequestHandle,
        options: &PhpArray,
    ) -> Result<ResponseHandle, Throwable>;

    /// `getName()`.
    fn get_name(&self) -> PhpString;

    /// `setFragmentPath($path)` of a `RoutableFragmentRenderer`; `false`
    /// for a renderer without that method.
    fn set_fragment_path(&self, _path: PhpString) -> bool {
        false
    }
}

/// A renderer as a container service: a PHP object holding it.
#[derive(Clone)]
pub struct FragmentRendererObject(pub Arc<dyn FragmentRendererInterface>);

impl std::fmt::Debug for FragmentRendererObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("FragmentRendererObject")
            .field(&self.0.get_name())
            .finish()
    }
}

impl PhpObject for FragmentRendererObject {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\HttpKernel\\Fragment\\FragmentRendererInterface"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    /// `setFragmentPath($path)`, the method call of the renderer services.
    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        if !name.eq_ignore_ascii_case("setFragmentPath") {
            return None;
        }
        let path = arguments
            .first()
            .and_then(Value::to_php_string)
            .unwrap_or_default();
        self.0.set_fragment_path(path).then_some(Ok(Value::Null))
    }
}

impl FragmentRendererObject {
    /// The renderer as a PHP value.
    pub fn value(renderer: Arc<dyn FragmentRendererInterface>) -> Value {
        Value::Object(Arc::new(Self(renderer)))
    }

    /// The renderer a PHP value holds, if it is one.
    pub fn of(value: &Value) -> Option<Arc<dyn FragmentRendererInterface>> {
        match value {
            Value::Object(o) => o.downcast_ref::<Self>().map(|r| Arc::clone(&r.0)),
            _ => None,
        }
    }
}

/// `RoutableFragmentRenderer`: the fragment path its subclasses generate
/// controller URIs under (`/_fragment` until `setFragmentPath()`).
#[derive(Debug)]
pub struct RoutableFragmentRenderer {
    fragment_path: Mutex<PhpString>,
}

impl Default for RoutableFragmentRenderer {
    fn default() -> Self {
        Self {
            fragment_path: Mutex::new(PhpString::from("/_fragment")),
        }
    }
}

impl RoutableFragmentRenderer {
    /// `setFragmentPath($path)`.
    pub fn set_fragment_path(&self, path: impl Into<PhpString>) {
        *self
            .fragment_path
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = path.into();
    }

    /// `$this->fragmentPath`.
    pub fn fragment_path(&self) -> PhpString {
        self.fragment_path
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `generateFragmentUri($reference, $request, $absolute, $strict)`: an
    /// unsigned URI of the fragment path.
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's signature")]
    pub fn generate_fragment_uri(
        &self,
        reference: &mut ControllerReference,
        request: &RequestHandle,
        absolute: bool,
        strict: bool,
    ) -> Result<PhpString, Throwable> {
        FragmentUriGenerator::new(self.fragment_path(), None, None).generate(
            reference,
            Some(request),
            absolute,
            strict,
            false,
        )
    }
}

/// `(string) $value`: an array is `"Array"` (PHP warns), an object
/// without `__toString()` an `\Error`.
pub(crate) fn php_string(value: &Value) -> Result<PhpString, Throwable> {
    match value {
        Value::Array(_) => Ok(PhpString::from("Array")),
        Value::Object(o) => o.to_php_string().ok_or_else(|| {
            crate::exception::PhpException::new(
                crate::exception::PhpClass::Error,
                format!(
                    "Object of class {} could not be converted to string",
                    o.class()
                ),
            )
            .throwable()
        }),
        other => Ok(other.to_php_string().unwrap_or_default()),
    }
}
