//! Each filter and function of an extension has its Rust function in
//! [`Extension::named_functions`], so a template that is read at run time can
//! use it.
//!
//! Upstream: none

use std::sync::Arc;

use rstest::rstest;
use symfony_asset::Packages;
use symfony_http_foundation::request_stack::RequestStack;
use symfony_http_foundation::url_helper::UrlHelper;
use symfony_routing::request_context::RequestContext;
use symfony_routing::route_collection::RouteCollection;
use symfony_routing::url_generator::UrlGenerator;
use symfony_security_http::logout::LogoutUrlGenerator;
#[cfg(feature = "emoji")]
use symfony_twig_bridge::extension::EmojiExtension;
use symfony_twig_bridge::extension::{
    AssetExtension, CsrfExtension, DumpExtension, ExpressionExtension, FormExtension,
    HtmlSanitizerExtension, HttpFoundationExtension, HttpKernelExtension, ImportMapExtension,
    LogoutUrlExtension, RoutingExtension, SecurityExtension, SerializerExtension,
    TranslationExtension, WebLinkExtension, WorkflowExtension, YamlExtension,
};
use symfony_var_dumper::VarCloner;
use symfony_workflow::registry::Registry;
use twig::extension::Extension;
use twig::interpreter::functions::missing;

use crate::html_sanitizer_extension_test::{MockSanitizer, Sanitizers};

fn html_sanitizer() -> HtmlSanitizerExtension {
    let sanitizers = Sanitizers {
        foo: MockSanitizer::new("foo"),
        bar: MockSanitizer::new("bar"),
    };
    HtmlSanitizerExtension::new(Arc::new(sanitizers), None)
}

fn routing() -> RoutingExtension {
    RoutingExtension::new(Box::new(UrlGenerator::new(
        RouteCollection::default(),
        RequestContext::default(),
        None,
        None,
    )))
}

#[rstest]
#[case::asset(AssetExtension::new(Arc::new(Packages::default())))]
#[case::csrf(CsrfExtension)]
#[case::dump(DumpExtension::new(Box::new(VarCloner::default()), None))]
#[cfg_attr(feature = "emoji", case::emoji(EmojiExtension::new(None).unwrap()))]
#[case::expression(ExpressionExtension)]
#[case::form(FormExtension::new(None))]
#[case::html_sanitizer(html_sanitizer())]
#[case::http_foundation(HttpFoundationExtension::new(UrlHelper::new(
    RequestStack::default(),
    None
)))]
#[case::http_kernel(HttpKernelExtension)]
#[case::import_map(ImportMapExtension)]
#[case::logout_url(LogoutUrlExtension::new(Arc::new(LogoutUrlGenerator::new(None, None, None))))]
#[case::routing(routing())]
#[case::security(SecurityExtension::new(None, None))]
#[case::serializer(SerializerExtension)]
#[case::translation(TranslationExtension::new(None))]
#[case::web_link(WebLinkExtension::new(RequestStack::default()))]
#[case::workflow(WorkflowExtension::new(Arc::new(Registry::default())))]
#[case::yaml(YamlExtension)]
fn each_callable_has_a_function(#[case] extension: impl Extension) {
    assert_eq!(missing(&extension), Vec::<String>::new());
}
