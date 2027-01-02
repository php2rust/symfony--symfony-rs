//! The `#[AsTwigFunction]` and `#[AsTwigFilter]` attributes of the
//! extensions that provide nothing else: what `new
//! AttributeExtension($class)` reads of them.
//!
//! PHP reads the attributes of the methods by reflection. Here each
//! extension gives its methods, in their order, with the attribute of
//! each; a method's parameters and Rust function are those of the callable
//! of the same name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none (the attributes of the extensions)

use twig::callable::{SafeCallback, TwigCallable};
use twig::extension::attribute::{
    AsTwigFilter, AsTwigFunction, ClassMetadata, MethodMetadata, MethodParameter, TwigAttribute,
};
use twig::interpreter::functions::NamedFunction;

use super::{
    AssetExtension, EmojiExtension, ExpressionExtension, HtmlSanitizerExtension,
    HttpFoundationExtension, LogoutUrlExtension, RoutingExtension, SecurityExtension,
    WebLinkExtension, WorkflowExtension, YamlExtension,
};

/// What the attributes of an extension of the bridge declare, and its Rust
/// functions.
type Declared = (ClassMetadata, &'static [NamedFunction]);

/// The class of an extension and what it declares.
type Extension = (&'static str, fn() -> Declared);

/// Each extension with attributes.
const EXTENSIONS: [Extension; 11] = [
    (AssetExtension::CLASS, || {
        (
            AssetExtension::attributes(),
            AssetExtension::rust_functions(),
        )
    }),
    (EmojiExtension::CLASS, || {
        (
            EmojiExtension::attributes(),
            EmojiExtension::rust_functions(),
        )
    }),
    (ExpressionExtension::CLASS, || {
        (
            ExpressionExtension::attributes(),
            ExpressionExtension::rust_functions(),
        )
    }),
    (HtmlSanitizerExtension::CLASS, || {
        (
            HtmlSanitizerExtension::attributes(),
            HtmlSanitizerExtension::rust_functions(),
        )
    }),
    (HttpFoundationExtension::CLASS, || {
        (
            HttpFoundationExtension::attributes(),
            HttpFoundationExtension::rust_functions(),
        )
    }),
    (LogoutUrlExtension::CLASS, || {
        (
            LogoutUrlExtension::attributes(),
            LogoutUrlExtension::rust_functions(),
        )
    }),
    (RoutingExtension::CLASS, || {
        (
            RoutingExtension::attributes(),
            RoutingExtension::rust_functions(),
        )
    }),
    (SecurityExtension::CLASS, || {
        (
            SecurityExtension::attributes(),
            SecurityExtension::rust_functions(),
        )
    }),
    (WebLinkExtension::CLASS, || {
        (
            WebLinkExtension::attributes(),
            WebLinkExtension::rust_functions(),
        )
    }),
    (WorkflowExtension::CLASS, || {
        (
            WorkflowExtension::attributes(),
            WorkflowExtension::rust_functions(),
        )
    }),
    (YamlExtension::CLASS, || {
        (YamlExtension::attributes(), YamlExtension::rust_functions())
    }),
];

/// What `new AttributeExtension($class)` reads of an extension of the
/// bridge, and the Rust functions that it names; `None` for another class.
#[must_use]
pub fn declared_by(class: &str) -> Option<Declared> {
    let class = class.trim_start_matches('\\');
    EXTENSIONS
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(class))
        .map(|(_, declared)| declared())
}

/// The attribute of a method, by the name of its function or filter.
#[derive(Clone, Copy)]
pub enum Declaration {
    /// `#[AsTwigFunction($name)]`.
    Function(&'static str),
    /// `#[AsTwigFunction($name, isSafe: ['html'])]` of a method whose first
    /// parameter is the environment.
    HtmlFunction(&'static str),
    /// `#[AsTwigFunction($name, isSafeCallback: $callback)]`.
    FunctionWithSafeCallback(&'static str, SafeCallback),
    /// `#[AsTwigFilter($name)]`.
    Filter(&'static str),
    /// `#[AsTwigFilter($name, isSafe: ['html'])]`.
    HtmlFilter(&'static str),
}

impl Declaration {
    fn attribute(self) -> TwigAttribute {
        let html = || Some(vec!["html".to_owned()]);
        match self {
            Self::Function(name) => TwigAttribute::Function(AsTwigFunction {
                name: name.to_owned(),
                ..AsTwigFunction::default()
            }),
            Self::HtmlFunction(name) => TwigAttribute::Function(AsTwigFunction {
                name: name.to_owned(),
                is_safe: html(),
                ..AsTwigFunction::default()
            }),
            Self::FunctionWithSafeCallback(name, callback) => {
                TwigAttribute::Function(AsTwigFunction {
                    name: name.to_owned(),
                    is_safe_callback: Some(callback),
                    ..AsTwigFunction::default()
                })
            }
            Self::Filter(name) => TwigAttribute::Filter(AsTwigFilter {
                name: name.to_owned(),
                ..AsTwigFilter::default()
            }),
            Self::HtmlFilter(name) => TwigAttribute::Filter(AsTwigFilter {
                name: name.to_owned(),
                is_safe: html(),
                ..AsTwigFilter::default()
            }),
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Function(name)
            | Self::HtmlFunction(name)
            | Self::FunctionWithSafeCallback(name, _)
            | Self::Filter(name)
            | Self::HtmlFilter(name) => name,
        }
    }

    const fn has_environment(self) -> bool {
        matches!(self, Self::HtmlFunction(_))
    }
}

/// The class `name`, whose methods declare `declarations`: `(method,
/// attribute)` in the order of the methods. `callables` are the functions
/// and filters the extension provides.
pub fn class_metadata(
    name: &str,
    callables: &[TwigCallable],
    declarations: &[(&str, Declaration)],
) -> ClassMetadata {
    let methods = declarations
        .iter()
        .map(|(method, declaration)| {
            let rust = callables
                .iter()
                .find(|callable| callable.name() == declaration.name().as_bytes())
                .and_then(TwigCallable::rust_callable);
            let parameters = rust.map_or_else(Vec::new, |rust| {
                rust.parameters
                    .iter()
                    .enumerate()
                    .map(|(index, parameter)| {
                        let type_name = (index == 0 && declaration.has_environment())
                            .then_some("Twig\\Environment");
                        MethodParameter::new(parameter.clone(), type_name)
                    })
                    .collect()
            });
            MethodMetadata {
                name: (*method).to_owned(),
                parameters,
                attributes: vec![declaration.attribute()],
                rust: rust.map(|rust| rust.path.clone()),
            }
        })
        .collect();
    ClassMetadata {
        name: name.to_owned(),
        methods,
    }
}
