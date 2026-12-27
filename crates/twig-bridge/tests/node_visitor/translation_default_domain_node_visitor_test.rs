//! Port of Tests/NodeVisitor/TranslationDefaultDomainNodeVisitorTest.php.
//!
//! Upstream: symfony/twig-bridge Tests/NodeVisitor/TranslationDefaultDomainNodeVisitorTest.php

use symfony_twig_bridge::extension::translation_extension::definition::{
    TranslationDefaultDomainNodeVisitor, TranslationNodeVisitor,
};
use twig::Node;
use twig::node::expression::array;
use twig::node_visitor::NodeVisitor;

use super::{
    environment, get_module, get_trans_default_domain_tag, get_trans_filter, get_trans_tag,
};

const MESSAGE: &str = "message";
const DOMAIN: &str = "domain";

/// `getDefaultDomainAssignmentTestData()`.
fn get_default_domain_assignment_test_data() -> Vec<Node> {
    vec![
        get_trans_filter(MESSAGE, None, None),
        get_trans_tag(MESSAGE, None),
        // with named arguments
        get_trans_filter(
            MESSAGE,
            None,
            Some(vec![("arguments", array(Vec::new(), 0))]),
        ),
    ]
}

/// Visits `node` after `visit`ing the node before it, checks that the
/// visitor returns the node itself, and extracts its messages.
fn visit_after(before: &Node, node: &Node, expected_domain: Option<&str>) {
    let env = environment();
    let mut visitor = TranslationDefaultDomainNodeVisitor::default();

    let entered = visitor.enter_node(before.clone(), &env).unwrap();
    visitor.leave_node(entered, &env).unwrap();

    // visit tested node
    let entered_node = visitor.enter_node(node.clone(), &env).unwrap();
    let leaved_node = visitor.leave_node(node.clone(), &env).unwrap().unwrap();
    assert!(node.ptr_eq(&entered_node));
    assert!(node.ptr_eq(&leaved_node));

    // extracting tested node messages
    let mut visitor = TranslationNodeVisitor::default();
    visitor.enable();
    visitor.enter_node(node.clone(), &env).unwrap();
    visitor.leave_node(node.clone(), &env).unwrap();

    assert_eq!(
        vec![(
            Some(MESSAGE.as_bytes().to_vec()),
            expected_domain.map(|domain| domain.as_bytes().to_vec()),
        )],
        visitor.get_messages()
    );
}

#[test]
fn testDefaultDomainAssignment() {
    for node in get_default_domain_assignment_test_data() {
        // visit trans_default_domain tag
        let default_domain = get_trans_default_domain_tag(DOMAIN);
        visit_after(&default_domain, &node, Some(DOMAIN));
    }
}

#[test]
fn testNewModuleWithoutDefaultDomainTag() {
    for node in get_default_domain_assignment_test_data() {
        // visit trans_default_domain tag
        let new_module = get_module("test");
        visit_after(&new_module, &node, None);
    }
}
