//! Node/ArrayNodeTest.php at symfony/expression-language v8.1.15 (with
//! `AbstractNodeTestCase`'s tests). Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/expression-language Tests/Node/ArrayNodeTest.php

use common::{assert_compile, assert_dump, assert_evaluate, c, no_functions, no_values};
use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_expression_language::node::{ArrayNode, NameNode, Node};

use crate::common;

fn get_array_node() -> Node {
    let mut array = ArrayNode::new();
    array.add_element(c("a"), Some(c("b")));
    array.add_element(c("b"), None);
    Node::Array(array)
}

#[test]
fn testEvaluate() {
    assert_evaluate(
        php_array!["b" => "a", 0 => "b"],
        &get_array_node(),
        &no_values(),
        &no_functions(),
    );
}

#[test]
fn testCompile() {
    assert_compile(
        "[\"b\" => \"a\", 0 => \"b\"]",
        &get_array_node(),
        &no_functions(),
    );
}

#[test]
fn testDump() {
    assert_dump("{\"b\": \"a\", 0: \"b\"}", &get_array_node());

    let mut array = ArrayNode::new();
    array.add_element(c("c"), Some(c("a\"b")));
    array.add_element(c("d"), Some(c("a\\b")));
    assert_dump(
        "{\"a\\\"b\": \"c\", \"a\\\\b\": \"d\"}",
        &Node::Array(array),
    );

    let mut array = ArrayNode::new();
    array.add_element(c("c"), None);
    array.add_element(c("d"), None);
    assert_dump("[\"c\", \"d\"]", &Node::Array(array));

    let name = |name: &str| Node::Name(NameNode::new(name));
    let cases = [
        (
            "{(key): \"first\", (other): \"second\"}",
            vec![("first", name("key")), ("second", name("other"))],
        ),
        (
            "{\"key\": \"first\", \"key\": \"second\"}",
            vec![("first", c("key")), ("second", c("key"))],
        ),
        ("{(true): \"value\"}", vec![("value", c(true))]),
        ("{(-1): \"value\"}", vec![("value", c(-1))]),
        ("{\"-1\": \"value\"}", vec![("value", c("-1"))]),
        ("[]", vec![]),
    ];
    for (expected, elements) in cases {
        let mut array = ArrayNode::new();
        for (value, key) in elements {
            array.add_element(c(value), Some(key));
        }
        assert_dump(expected, &Node::Array(array));
    }
}
