//! Port of Tests/Extension/AttributeDeclarationsTest.php. Each extension
//! gives what its attributes declare (`attributes()`); the extensions that
//! have none have no such function, so the second test only compares the
//! list with the files of upstream.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/AttributeDeclarationsTest.php

use std::collections::BTreeMap;
use std::sync::Arc;

use symfony_asset::Packages;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::url_helper::UrlHelper;
use symfony_routing::request_context::RequestContext;
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::UrlGenerator;
use symfony_security_http::logout::LogoutUrlGenerator;
use symfony_twig_bridge::extension::security_extension::SecurityChecker;
use symfony_twig_bridge::extension::{
    AssetExtension, EmojiExtension, ExpressionExtension, HtmlSanitizerExtension,
    HttpFoundationExtension, LogoutUrlExtension, RoutingExtension, SecurityExtension,
    WebLinkExtension, WorkflowExtension, YamlExtension,
};
use symfony_workflow::registry::Registry;
use twig::extension::Extension;
use twig::extension::attribute::{AttributeExtension, ClassMetadata};
use twig::{Node, TwigCallable};

use crate::html_sanitizer_extension_test::{MockSanitizer, Sanitizers};
use crate::security_extension_test::MockAuthorizationChecker;

/// What `describe()` gives of a callable: its method, the contexts it is
/// safe for, what it needs, whether it is variadic or deprecated, its
/// `pre_escape` and its `preserves_safety`.
type Description = (
    String,
    Option<Vec<Vec<u8>>>,
    [bool; 5],
    Option<Vec<u8>>,
    Vec<Vec<u8>>,
);

/// `describe($callables)`.
fn describe(callables: &[TwigCallable]) -> BTreeMap<Vec<u8>, Description> {
    callables
        .iter()
        .map(|callable| {
            let method = callable.callable().unwrap();
            (
                callable.name().to_vec(),
                (
                    method.rsplit("::").next().unwrap().to_owned(),
                    callable.get_safe(&Node::nodes(Vec::new(), 0)),
                    [
                        callable.get_needs_charset(),
                        callable.get_needs_environment(),
                        callable.get_needs_context(),
                        callable.is_variadic(),
                        callable.is_deprecated(),
                    ],
                    callable.get_pre_escape().map(<[u8]>::to_vec),
                    callable.get_preserves_safety(),
                ),
            )
        })
        .collect()
}

/// `provideExtensions()`, with the extension the test makes.
fn provide_extensions() -> Vec<(Box<dyn Extension>, ClassMetadata)> {
    let url_generator = UrlGenerator::new(
        RouteCollection::default(),
        RequestContext::default(),
        None,
        None,
    );
    vec![
        (
            Box::new(AssetExtension::new(Arc::new(Packages::default()))),
            AssetExtension::attributes(),
        ),
        (
            Box::new(EmojiExtension::new(None).unwrap()),
            EmojiExtension::attributes(),
        ),
        (
            Box::new(ExpressionExtension),
            ExpressionExtension::attributes(),
        ),
        (
            Box::new(HtmlSanitizerExtension::new(
                Arc::new(Sanitizers {
                    foo: MockSanitizer::new("foo"),
                    bar: MockSanitizer::new("bar"),
                }),
                None,
            )),
            HtmlSanitizerExtension::attributes(),
        ),
        (
            Box::new(HttpFoundationExtension::new(UrlHelper::new(
                RequestStack::default(),
                None,
            ))),
            HttpFoundationExtension::attributes(),
        ),
        (
            Box::new(LogoutUrlExtension::new(Arc::new(LogoutUrlGenerator::new(
                None, None, None,
            )))),
            LogoutUrlExtension::attributes(),
        ),
        (
            Box::new(RoutingExtension::new(Box::new(url_generator))),
            RoutingExtension::attributes(),
        ),
        (
            Box::new(SecurityExtension::new(
                Some(SecurityChecker::with_user_checker(Arc::new(
                    MockAuthorizationChecker::default(),
                ))),
                None,
            )),
            SecurityExtension::attributes(),
        ),
        (
            Box::new(WebLinkExtension::new(RequestStack::default())),
            WebLinkExtension::attributes(),
        ),
        (
            Box::new(WorkflowExtension::new(Arc::new(Registry::default()))),
            WorkflowExtension::attributes(),
        ),
        (Box::new(YamlExtension), YamlExtension::attributes()),
    ]
}

#[test]
fn testAttributesDeclareTheSameCallablesAsTheExtension() {
    for (extension, class) in provide_extensions() {
        assert_eq!(extension.name(), class.name);
        let attributes = AttributeExtension::new(class);
        let functions = attributes.get_functions().unwrap();
        let filters = attributes.get_filters().unwrap();

        assert!(!functions.is_empty() || !filters.is_empty());
        assert_eq!(
            describe(&extension.functions()),
            describe(&functions),
            "{}",
            extension.name()
        );
        assert_eq!(
            describe(&extension.filters()),
            describe(&filters),
            "{}",
            extension.name()
        );
        assert_eq!(
            describe(&extension.tests()),
            describe(&attributes.get_tests().unwrap())
        );
    }
}

#[test]
fn testEveryExtensionWithAttributesIsChecked() {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../upstream/symfony/twig-bridge/Extension"
    );
    let Ok(files) = std::fs::read_dir(dir) else {
        eprintln!("skipped: {dir} is not fetched (scripts/fetch-upstream.sh)");
        return;
    };
    let checked: Vec<String> = provide_extensions()
        .into_iter()
        .map(|(_, class)| class.name)
        .collect();

    for file in files {
        let path = file.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let code = std::fs::read_to_string(&path).unwrap();
        if name.ends_with("Extension")
            && (code.contains("#[AsTwigFunction(") || code.contains("#[AsTwigFilter("))
        {
            assert!(
                checked.contains(&format!("Symfony\\Bridge\\Twig\\Extension\\{name}")),
                "{name}"
            );
        }
    }
}
