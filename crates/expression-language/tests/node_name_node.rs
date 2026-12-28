//! Node/NameNodeTest.php at symfony/expression-language v8.1.15. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: symfony/expression-language Tests/Node/NameNodeTest.php

use common::{assert_compile, assert_dump, assert_evaluate, no_functions};
use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_expression_language::node::{NameNode, Node};

use crate::common;

#[test]
fn testEvaluate() {
    assert_evaluate(
        "bar",
        &Node::Name(NameNode::new("foo")),
        &php_array!["foo" => "bar"],
        &no_functions(),
    );
}

#[test]
fn testCompile() {
    assert_compile("$foo", &Node::Name(NameNode::new("foo")), &no_functions());
}

#[test]
fn testDump() {
    assert_dump("foo", &Node::Name(NameNode::new("foo")));
}
