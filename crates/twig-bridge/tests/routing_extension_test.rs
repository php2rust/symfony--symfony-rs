//! RoutingExtensionTest.php at symfony/twig-bridge 934f61e2. Names, data
//! and assertions are PHPUnit's; the generator stub is a struct.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/RoutingExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "Twig's environment takes its extensions as `Rc`s"
)]

use std::rc::Rc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString};
use symfony_routing::exception::Error as RoutingError;
use symfony_routing::request_context::RequestContext;
use symfony_routing::url_generator::{ReferenceType, UrlGeneratorInterface};
use symfony_twig_bridge::extension::RoutingExtension;
use twig::environment::{Autoescape, Environment, EnvironmentOptions};
use twig::node::NodeClass;
use twig::source::Source;

/// `$this->createStub(UrlGeneratorInterface::class)`.
#[derive(Default)]
struct UrlGeneratorStub {
    context: RequestContext,
}

impl UrlGeneratorInterface for UrlGeneratorStub {
    fn generate(&self, _: &[u8], _: PhpArray, _: ReferenceType) -> Result<PhpString, RoutingError> {
        Ok(PhpString::default())
    }

    fn set_context(&mut self, context: RequestContext) {
        self.context = context;
    }

    fn context(&self) -> &RequestContext {
        &self.context
    }
}

#[test]
fn testEscaping() {
    // getEscapingTemplates()
    for (template, must_be_escaped) in [
        (r#"{{ path("foo") }}"#, false),
        (r#"{{ path("foo", {}) }}"#, false),
        (r#"{{ path("foo", { foo: "foo" }) }}"#, false),
        (r#"{{ path("foo", foo) }}"#, true),
        (r#"{{ path("foo", { foo: foo }) }}"#, true),
        (r#"{{ path("foo", { foo: ["foo", "bar"] }) }}"#, true),
        (r#"{{ path("foo", { foo: "foo", bar: "bar" }) }}"#, true),
        (r#"{{ path(name = "foo", parameters = {}) }}"#, false),
        (
            r#"{{ path(name = "foo", parameters = { foo: "foo" }) }}"#,
            false,
        ),
        (r#"{{ path(name = "foo", parameters = foo) }}"#, true),
        (
            r#"{{ path(name = "foo", parameters = { foo: ["foo", "bar"] }) }}"#,
            true,
        ),
        (
            r#"{{ path(name = "foo", parameters = { foo: foo }) }}"#,
            true,
        ),
        (
            r#"{{ path(name = "foo", parameters = { foo: "foo", bar: "bar" }) }}"#,
            true,
        ),
    ] {
        let twig = Environment::with_options(
            vec![Rc::new(RoutingExtension::new(Box::new(
                UrlGeneratorStub::default(),
            )))],
            EnvironmentOptions {
                debug: true,
                autoescape: Autoescape::Strategy(b"html".to_vec()),
                optimizations: 0,
                ..EnvironmentOptions::default()
            },
        )
        .unwrap();
        let nodes = twig
            .parse(twig.tokenize(Source::new(template, "")).unwrap())
            .unwrap();
        let expr = nodes
            .get_node("body")
            .unwrap()
            .get_node(0_i64)
            .unwrap()
            .get_node("expr")
            .unwrap();
        assert_eq!(
            expr.class().is_a(NodeClass::FilterExpression),
            must_be_escaped,
            "{template}"
        );
    }
}
