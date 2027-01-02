//! Port of Symfony\Bridge\Twig\Extension\HttpKernelExtension.php and
//! HttpKernelRuntime.php: the `render()`, `render_*()`, the deprecated
//! `render_hinclude()` and `fragment_uri()` functions, on the runtime that holds the `HttpKernel` component's
//! fragment handler, and `controller()`, which makes a
//! `ControllerReference`.
//!
//! The runtime comes from the environment's runtime loaders, under
//! [`HttpKernelRuntime::CLASS`]. What the handler throws is the template's
//! exception, of its class and message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/HttpKernelExtension.php Extension/HttpKernelRuntime.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_kernel::controller_reference::ControllerReference;
use symfony_http_kernel::exception::{Throwable, to_thrown};
use symfony_http_kernel::fragment::{FragmentHandler, FragmentUri, FragmentUriGeneratorInterface};
use twig::callable::DeprecatedCallableInfo;
use twig::error::Error;
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;
use twig::{TwigCallable, named_functions};

use crate::php;

/// `Symfony\Bridge\Twig\Extension\HttpKernelExtension`.
#[derive(Debug, Default)]
pub struct HttpKernelExtension;

const RENDER_FRAGMENT: &str =
    "[Symfony\\Bridge\\Twig\\Extension\\HttpKernelRuntime, renderFragment]";
const RENDER_HINCLUDE_FRAGMENT: &str =
    "[Symfony\\Bridge\\Twig\\Extension\\HttpKernelRuntime, renderHIncludeFragment]";
const RENDER_FRAGMENT_STRATEGY: &str =
    "[Symfony\\Bridge\\Twig\\Extension\\HttpKernelRuntime, renderFragmentStrategy]";
const GENERATE_FRAGMENT_URI: &str =
    "[Symfony\\Bridge\\Twig\\Extension\\HttpKernelRuntime, generateFragmentUri]";
const CONTROLLER: &str = "Symfony\\Bridge\\Twig\\Extension\\HttpKernelExtension::controller";

impl HttpKernelExtension {
    /// `Symfony\Bridge\Twig\Extension\HttpKernelExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\HttpKernelExtension";

    /// `HttpKernelExtension::controller($controller, $attributes, $query)`.
    #[must_use]
    pub fn controller(
        controller: &[u8],
        attributes: PhpArray,
        query: PhpArray,
    ) -> ControllerReference {
        ControllerReference::new(controller, attributes, query)
    }
}

impl Extension for HttpKernelExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::http_kernel_extension",
            crate::extension::http_kernel_extension,
            [
                render_fragment,
                render_hinclude_fragment,
                render_fragment_strategy,
                generate_fragment_uri,
                controller
            ]
        )
    }

    fn functions(&self) -> Vec<TwigCallable> {
        let uri_and_options = || {
            vec![
                Parameter::required("uri"),
                Parameter::array_default("options"),
            ]
        };
        vec![
            TwigCallable::function("render", Some(RENDER_FRAGMENT))
                .rust(
                    "::symfony_twig_bridge::extension::http_kernel_extension::render_fragment",
                    uri_and_options(),
                )
                .safe(&["html"]),
            TwigCallable::function("render_hinclude", Some(RENDER_HINCLUDE_FRAGMENT))
                .rust(
                    "::symfony_twig_bridge::extension::http_kernel_extension::render_hinclude_fragment",
                    uri_and_options(),
                )
                .safe(&["html"])
                .deprecated(
                    DeprecatedCallableInfo::new("symfony/twig-bridge", "8.2").alternative(
                        Some("render_esi() or render(), or Symfony UX Turbo"),
                        None,
                        None,
                    ),
                ),
            TwigCallable::function("render_*", Some(RENDER_FRAGMENT_STRATEGY))
                .rust(
                    "::symfony_twig_bridge::extension::http_kernel_extension::render_fragment_strategy",
                    [vec![Parameter::required("strategy")], uri_and_options()].concat(),
                )
                .safe(&["html"]),
            TwigCallable::function("fragment_uri", Some(GENERATE_FRAGMENT_URI)).rust(
                "::symfony_twig_bridge::extension::http_kernel_extension::generate_fragment_uri",
                vec![
                    Parameter::required("controller"),
                    Parameter::with_default("absolute", twig::node::Attr::Bool(false)),
                    Parameter::with_default("strict", twig::node::Attr::Bool(true)),
                    Parameter::with_default("sign", twig::node::Attr::Bool(true)),
                ],
            ),
            TwigCallable::function("controller", Some(CONTROLLER)).rust(
                "::symfony_twig_bridge::extension::http_kernel_extension::controller",
                vec![
                    Parameter::required("controller"),
                    Parameter::array_default("attributes"),
                    Parameter::array_default("query"),
                ],
            ),
        ]
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// `Symfony\Bridge\Twig\Extension\HttpKernelRuntime`.
pub struct HttpKernelRuntime {
    handler: Arc<FragmentHandler>,
    fragment_uri_generator: Option<Arc<dyn FragmentUriGeneratorInterface>>,
}

impl fmt::Debug for HttpKernelRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpKernelRuntime")
            .field("handler", &self.handler)
            .field(
                "fragment_uri_generator",
                &self.fragment_uri_generator.is_some(),
            )
            .finish()
    }
}

/// What PHP throws, as the template's exception.
fn thrown(e: &Throwable) -> Error {
    Error::from(to_thrown(e.as_ref()))
}

/// `string|ControllerReference $uri`.
fn fragment_uri(value: &Value, method: &str, position: usize) -> Result<FragmentUri, Error> {
    if let Some(reference) = ControllerReference::of(value) {
        return Ok(FragmentUri::Controller(reference));
    }
    match value {
        Value::Object(_) | Value::Array(_) | Value::Null | Value::Resource(_) => {
            Err(php::type_error(
                method,
                position,
                "uri",
                &format!("{}|string", ControllerReference::CLASS),
                value,
            ))
        }
        _ => php::string(value, method, position, "uri").map(FragmentUri::Uri),
    }
}

impl HttpKernelRuntime {
    /// `Symfony\Bridge\Twig\Extension\HttpKernelRuntime`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\HttpKernelRuntime";

    /// `new HttpKernelRuntime($handler, $fragmentUriGenerator)`.
    #[must_use]
    pub fn new(
        handler: Arc<FragmentHandler>,
        fragment_uri_generator: Option<Arc<dyn FragmentUriGeneratorInterface>>,
    ) -> Self {
        Self {
            handler,
            fragment_uri_generator,
        }
    }

    /// `$this->handler->render(...)` as a `string` return value.
    fn render(
        &self,
        method: &str,
        uri: FragmentUri,
        strategy: &[u8],
        options: PhpArray,
    ) -> Result<PhpString, Error> {
        let content = self
            .handler
            .render(uri, &String::from_utf8_lossy(strategy), options)
            .map_err(|e| thrown(&e))?;
        content.ok_or_else(|| {
            Error::exception(
                "TypeError",
                format!("{method}(): Return value must be of type string, null returned"),
            )
        })
    }

    /// `renderFragment($uri, $options)`: the `strategy` option, `inline`
    /// by default.
    pub fn render_fragment(
        &self,
        uri: FragmentUri,
        mut options: PhpArray,
    ) -> Result<PhpString, Error> {
        let strategy = match options.get(&Key::from("strategy")).filter(|v| !v.is_null()) {
            Some(strategy) => php::string(
                strategy,
                "Symfony\\Component\\HttpKernel\\Fragment\\FragmentHandler::render",
                2,
                "renderer",
            )?,
            None => PhpString::from("inline"),
        };
        options.remove(&Key::from("strategy"));

        self.render(
            "Symfony\\Bridge\\Twig\\Extension\\HttpKernelRuntime::renderFragment",
            uri,
            strategy.as_bytes(),
            options,
        )
    }

    /// `renderFragmentStrategy($strategy, $uri, $options)`.
    pub fn render_fragment_strategy(
        &self,
        strategy: &[u8],
        uri: FragmentUri,
        options: PhpArray,
    ) -> Result<PhpString, Error> {
        self.render(
            "Symfony\\Bridge\\Twig\\Extension\\HttpKernelRuntime::renderFragmentStrategy",
            uri,
            strategy,
            options,
        )
    }

    /// `renderHIncludeFragment($uri, $options)`: deprecated since Symfony
    /// 8.2, use `render_fragment()` with the "esi" strategy or Symfony UX
    /// Turbo instead.
    pub fn render_hinclude_fragment(
        &self,
        uri: FragmentUri,
        options: PhpArray,
    ) -> Result<Option<PhpString>, Error> {
        self.handler
            .render(uri, "hinclude", options)
            .map_err(|e| thrown(&e))
    }

    /// `generateFragmentUri($controller, $absolute, $strict, $sign)`.
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's signature")]
    pub fn generate_fragment_uri(
        &self,
        controller: &mut ControllerReference,
        absolute: bool,
        strict: bool,
        sign: bool,
    ) -> Result<PhpString, Error> {
        let Some(generator) = &self.fragment_uri_generator else {
            return Err(Error::exception(
                "LogicException",
                format!(
                    "An instance of \"Symfony\\Component\\HttpKernel\\Fragment\\FragmentUriGeneratorInterface\" must be provided to use \"{}()\".",
                    "Symfony\\Bridge\\Twig\\Extension\\HttpKernelRuntime::generateFragmentUri"
                ),
            ));
        };

        generator
            .generate(controller, None, absolute, strict, sign)
            .map_err(|e| thrown(&e))
    }
}

#[expect(
    clippy::disallowed_types,
    reason = "Twig's environment shares its runtimes as `Rc`s"
)]
fn runtime(call: &Call<'_>) -> Result<std::rc::Rc<HttpKernelRuntime>, Error> {
    call.env
        .runtime_of::<HttpKernelRuntime>(HttpKernelRuntime::CLASS)
}

fn options(arguments: &[Value], i: usize, method: &str) -> Result<PhpArray, Error> {
    match arguments.get(i) {
        None => Ok(PhpArray::new()),
        Some(value) => php::array(value, method, i + 1, "options"),
    }
}

/// `render()`: `renderFragment()` on the runtime.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn render_fragment(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\HttpKernelRuntime::renderFragment";
    let runtime = runtime(call)?;
    let uri = fragment_uri(arguments.first().unwrap_or(&Value::Null), METHOD, 1)?;
    let options = options(&arguments, 1, METHOD)?;
    Ok(Value::String(runtime.render_fragment(uri, options)?))
}

/// `render_hinclude()`: `renderHIncludeFragment()` on the runtime.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn render_hinclude_fragment(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str =
        "Symfony\\Bridge\\Twig\\Extension\\HttpKernelRuntime::renderHIncludeFragment";
    let runtime = runtime(call)?;
    let uri = fragment_uri(arguments.first().unwrap_or(&Value::Null), METHOD, 1)?;
    let options = options(&arguments, 1, METHOD)?;
    Ok(runtime
        .render_hinclude_fragment(uri, options)?
        .map_or(Value::Null, Value::String))
}

/// `render_*()`: `renderFragmentStrategy()` on the runtime, the strategy
/// the name's dynamic part.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn render_fragment_strategy(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str =
        "Symfony\\Bridge\\Twig\\Extension\\HttpKernelRuntime::renderFragmentStrategy";
    let runtime = runtime(call)?;
    let strategy = php::string(
        arguments.first().unwrap_or(&Value::Null),
        METHOD,
        1,
        "strategy",
    )?;
    let uri = fragment_uri(arguments.get(1).unwrap_or(&Value::Null), METHOD, 2)?;
    let options = options(&arguments, 2, METHOD)?;
    Ok(Value::String(runtime.render_fragment_strategy(
        strategy.as_bytes(),
        uri,
        options,
    )?))
}

/// `fragment_uri()`: `generateFragmentUri()` on the runtime.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn generate_fragment_uri(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\HttpKernelRuntime::generateFragmentUri";
    let runtime = runtime(call)?;
    let value = arguments.first().unwrap_or(&Value::Null);
    let mut controller = ControllerReference::of(value).ok_or_else(|| {
        php::type_error(METHOD, 1, "controller", ControllerReference::CLASS, value)
    })?;
    let flag = |i: usize, name: &str, default: bool| match arguments.get(i) {
        None => Ok(default),
        Some(value) => php::bool(value, METHOD, i + 1, name),
    };
    let absolute = flag(1, "absolute", false)?;
    let strict = flag(2, "strict", true)?;
    let sign = flag(3, "sign", true)?;
    Ok(Value::String(runtime.generate_fragment_uri(
        &mut controller,
        absolute,
        strict,
        sign,
    )?))
}

/// `controller()`: `HttpKernelExtension::controller()`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn controller(_: &Call<'_>, arguments: Vec<Value>) -> R {
    let controller = php::string(
        arguments.first().unwrap_or(&Value::Null),
        CONTROLLER,
        1,
        "controller",
    )?;
    let array = |i: usize, name: &str| match arguments.get(i) {
        None => Ok(PhpArray::new()),
        Some(value) => php::array(value, CONTROLLER, i + 1, name),
    };
    let attributes = array(1, "attributes")?;
    let query = array(2, "query")?;
    Ok(HttpKernelExtension::controller(controller.as_bytes(), attributes, query).into_value())
}
