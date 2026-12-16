//! Tests/NodeVisitor, and its `TwigNodeProvider`.
//!
//! Upstream: symfony/twig-bridge Tests/NodeVisitor/TwigNodeProvider.php

#![expect(
    clippy::disallowed_types,
    reason = "twig shares callables (Rc), as PHP shares objects"
)]

mod scope_test;
mod translation_default_domain_node_visitor_test;
mod translation_node_visitor_test;

use std::rc::Rc;
use std::sync::Arc;

use symfony_twig_bridge::extension::translation_extension::definition::{
    trans_default_domain_node, trans_node,
};
use twig::node::expression::{self, constant};
use twig::node::statement::{body, macros, module};
use twig::{
    Attr, Autoescape, Environment, EnvironmentOptions, Node, NodeClass, Source, TwigCallable,
};

/// `new Environment(new ArrayLoader(), ['cache' => false, 'autoescape' =>
/// false, 'optimizations' => 0])`.
fn environment() -> Environment {
    Environment::with_options(
        Vec::new(),
        EnvironmentOptions {
            autoescape: Autoescape::Off,
            optimizations: 0,
            ..EnvironmentOptions::default()
        },
    )
    .unwrap()
}

/// `getModule($content)`.
fn get_module(content: &str) -> Node {
    module(
        body(vec![constant(Attr::str(content), 0)], 0),
        None,
        Node::empty(0),
        macros(Vec::new()).unwrap(),
        Node::empty(0),
        Node::empty(0),
        &Arc::new(Source::new("", "")),
    )
    .unwrap()
}

/// `getTransFilter($message, $domain, $arguments)`.
fn get_trans_filter(
    message: &str,
    domain: Option<&str>,
    arguments: Option<Vec<(&str, Node)>>,
) -> Node {
    let arguments = match arguments {
        Some(arguments) => Node::nodes(
            arguments
                .into_iter()
                .map(|(name, node)| (twig::Key::from(name), node))
                .collect(),
            0,
        ),
        None => match domain {
            Some(domain) => Node::list(
                vec![
                    expression::array(Vec::new(), 0),
                    constant(Attr::str(domain), 0),
                ],
                0,
            ),
            None => Node::list(Vec::new(), 0),
        },
    };

    trans_filter(constant(Attr::str(message), 0), arguments)
}

/// `new FilterExpression($node, new TwigFilter('trans'), $arguments, 0)`.
fn trans_filter(node: Node, arguments: Node) -> Node {
    expression::filter(
        NodeClass::FilterExpression,
        node,
        Rc::new(TwigCallable::filter("trans", None)),
        arguments,
        0,
    )
    .unwrap()
}

/// `getTransTag($message, $domain)`.
fn get_trans_tag(message: &str, domain: Option<&str>) -> Node {
    trans_node(
        Node::new(
            NodeClass::BodyNode,
            Vec::new(),
            vec![("data", Attr::str(message))],
            0,
        ),
        domain.map(|domain| constant(Attr::str(domain), 0)),
        None,
        None,
        None,
        0,
    )
}

/// `getTransDefaultDomainTag($domain)`.
fn get_trans_default_domain_tag(domain: &str) -> Node {
    trans_default_domain_node(constant(Attr::str(domain), 0), 0)
}
