//! Port of Symfony\Bridge\Twig\Extension\RoutingExtension.php: the
//! `path()` and `url()` functions, from Routing's URL generator.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/RoutingExtension.php

use std::any::Any;
use std::fmt;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_routing::url_generator::{ReferenceType, UrlGeneratorInterface};
use twig::error::Error;
use twig::extension::Extension;
use twig::extension::attribute::ClassMetadata;
use twig::interpreter::functions::NamedFunction;
use twig::node::{Node, NodeClass};
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;
use twig::{TwigCallable, named_functions};

use super::attribute_declarations::{Declaration, class_metadata};
use crate::php;

/// `Symfony\Bridge\Twig\Extension\RoutingExtension`.
pub struct RoutingExtension {
    generator: Box<dyn UrlGeneratorInterface>,
}

impl fmt::Debug for RoutingExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RoutingExtension").finish_non_exhaustive()
    }
}

const GET_PATH: &str = "Symfony\\Bridge\\Twig\\Extension\\RoutingExtension::getPath";
const GET_URL: &str = "Symfony\\Bridge\\Twig\\Extension\\RoutingExtension::getUrl";

impl RoutingExtension {
    /// `Symfony\Bridge\Twig\Extension\RoutingExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\RoutingExtension";

    /// The Rust functions of the callables
    /// ([`Extension::named_functions`]).
    #[must_use]
    pub fn rust_functions() -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::routing_extension",
            crate::extension::routing_extension,
            [path, url]
        )
    }

    /// What the attributes of the class declare: `new
    /// AttributeExtension(RoutingExtension::class)`.
    #[must_use]
    pub fn attributes() -> ClassMetadata {
        class_metadata(
            Self::CLASS,
            &functions(),
            &[
                (
                    "getPath",
                    Declaration::FunctionWithSafeCallback("path", is_url_generation_safe),
                ),
                (
                    "getUrl",
                    Declaration::FunctionWithSafeCallback("url", is_url_generation_safe),
                ),
            ],
        )
    }

    /// `new RoutingExtension($generator)`.
    #[must_use]
    pub fn new(generator: Box<dyn UrlGeneratorInterface>) -> Self {
        Self { generator }
    }

    fn generate(
        &self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, Error> {
        self.generator
            .generate(name, parameters, reference_type)
            .map_err(|e| Error::exception(e.class().name(), e.message().as_bytes()))
    }

    /// `getPath($name, $parameters, $relative)`.
    pub fn get_path(
        &self,
        name: &[u8],
        parameters: PhpArray,
        relative: bool,
    ) -> Result<PhpString, Error> {
        let reference_type = if relative {
            ReferenceType::RelativePath
        } else {
            ReferenceType::AbsolutePath
        };
        self.generate(name, parameters, reference_type)
    }

    /// `getUrl($name, $parameters, $schemeRelative)`.
    pub fn get_url(
        &self,
        name: &[u8],
        parameters: PhpArray,
        scheme_relative: bool,
    ) -> Result<PhpString, Error> {
        let reference_type = if scheme_relative {
            ReferenceType::NetworkPath
        } else {
            ReferenceType::AbsoluteUrl
        };
        self.generate(name, parameters, reference_type)
    }

    /// `isUrlGenerationSafe($argsNode)`: `['html']` when the URL has at
    /// most one query parameter, known at compile time (no parameters, or
    /// a literal hash of at most one constant value); `[]` otherwise.
    ///
    /// The URL generation process percent encodes non-alphanumeric
    /// characters, so the only character that must be escaped in HTML is
    /// the ampersand that separates query parameters.
    #[must_use]
    pub fn is_url_generation_safe(args_node: &Node) -> Vec<Vec<u8>> {
        // support named arguments
        let params_node = if args_node.has_node("parameters") {
            args_node.get_node("parameters").ok()
        } else if args_node.has_node(1_i64) {
            args_node.get_node(1_i64).ok()
        } else {
            None
        };

        let safe = match &params_node {
            None => true,
            Some(params) => {
                params.class().is_a(NodeClass::ArrayExpression)
                    && params.count() <= 2
                    && (!params.has_node(1_i64)
                        || params
                            .get_node(1_i64)
                            .is_ok_and(|n| n.class().is_a(NodeClass::ConstantExpression)))
            }
        };

        if safe {
            vec![b"html".to_vec()]
        } else {
            Vec::new()
        }
    }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the safe callback's type: `None` is not safe for any context"
)]
pub fn is_url_generation_safe(args_node: &Node) -> Option<Vec<Vec<u8>>> {
    Some(RoutingExtension::is_url_generation_safe(args_node))
}

/// `getFunctions()`.
fn functions() -> Vec<TwigCallable> {
    let parameters = |flag: &str| {
        vec![
            Parameter::required("name"),
            Parameter::array_default("parameters"),
            Parameter::with_default(flag, twig::node::Attr::Bool(false)),
        ]
    };
    vec![
        TwigCallable::function("url", Some(GET_URL))
            .rust(
                "::symfony_twig_bridge::extension::routing_extension::url",
                parameters("schemeRelative"),
            )
            .safe_callback(is_url_generation_safe),
        TwigCallable::function("path", Some(GET_PATH))
            .rust(
                "::symfony_twig_bridge::extension::routing_extension::path",
                parameters("relative"),
            )
            .safe_callback(is_url_generation_safe),
    ]
}

impl Extension for RoutingExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        Self::rust_functions()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

type Generate = fn(&RoutingExtension, &[u8], PhpArray, bool) -> Result<PhpString, Error>;

fn call_generator(
    call: &Call<'_>,
    arguments: &[Value],
    method: &str,
    flag: &str,
    generate: Generate,
) -> R {
    let extension =
        crate::service::extension_of::<RoutingExtension>(call.env, RoutingExtension::CLASS)?;
    let extension = &*extension;
    let argument = |i: usize| arguments.get(i).cloned();
    let name = php::string(&argument(0).unwrap_or(Value::Null), method, 1, "name")?;
    let parameters = match argument(1) {
        None => PhpArray::new(),
        Some(value) => php::array(&value, method, 2, "parameters")?,
    };
    let flag = match argument(2) {
        None => false,
        Some(value) => php::bool(&value, method, 3, flag)?,
    };
    Ok(Value::String(generate(
        extension,
        name.as_bytes(),
        parameters,
        flag,
    )?))
}

/// The `path(name, parameters, relative)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn path(call: &Call<'_>, arguments: Vec<Value>) -> R {
    call_generator(
        call,
        &arguments,
        GET_PATH,
        "relative",
        RoutingExtension::get_path,
    )
}

/// The `url(name, parameters, schemeRelative)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn url(call: &Call<'_>, arguments: Vec<Value>) -> R {
    call_generator(
        call,
        &arguments,
        GET_URL,
        "schemeRelative",
        RoutingExtension::get_url,
    )
}
