//! Port of Tests/NodeVisitor/TranslationNodeVisitorTest.php. A message is
//! `(message, domain)`, `None` for PHP's `null`.
//!
//! Upstream: symfony/twig-bridge Tests/NodeVisitor/TranslationNodeVisitorTest.php

use symfony_twig_bridge::extension::translation_extension::definition::{
    Message, TranslationNodeVisitor,
};
use twig::node::expression::{array, constant, context_variable};
use twig::node_visitor::NodeVisitor;
use twig::{Attr, Node};

use super::{environment, get_trans_filter, get_trans_tag, trans_filter};

fn message(message: &str, domain: Option<&str>) -> Message {
    (
        Some(message.as_bytes().to_vec()),
        domain.map(|domain| domain.as_bytes().to_vec()),
    )
}

fn test_messages_extraction(node: Node, expected_messages: &[Message]) {
    let env = environment();
    let mut visitor = TranslationNodeVisitor::default();
    visitor.enable();
    let node = visitor.enter_node(node, &env).unwrap();
    visitor.leave_node(node, &env).unwrap();
    assert_eq!(expected_messages, visitor.get_messages().as_slice());
}

#[test]
fn testMessageExtractionWithInvalidDomainNode() {
    let message = "new key";

    let n = Node::list(
        vec![array(Vec::new(), 0), context_variable(b"variable", 0)],
        0,
    );

    let node = trans_filter(constant(Attr::str(message), 0), n);

    test_messages_extraction(
        node,
        &[self::message(
            message,
            Some(TranslationNodeVisitor::UNDEFINED_DOMAIN),
        )],
    );
}

/// `getMessagesExtractionTestData()`.
fn get_messages_extraction_test_data() -> Vec<(Node, Vec<Message>)> {
    let message = "new key";
    let domain = "domain";

    vec![
        (
            get_trans_filter(message, None, None),
            vec![self::message(message, None)],
        ),
        (
            get_trans_tag(message, None),
            vec![self::message(message, None)],
        ),
        (
            get_trans_filter(message, Some(domain), None),
            vec![self::message(message, Some(domain))],
        ),
        (
            get_trans_tag(message, Some(domain)),
            vec![self::message(message, Some(domain))],
        ),
    ]
}

#[test]
fn testMessagesExtraction() {
    for (node, expected_messages) in get_messages_extraction_test_data() {
        test_messages_extraction(node, &expected_messages);
    }
}
