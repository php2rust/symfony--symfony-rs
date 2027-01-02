//! Node/ConditionalNodeTest.php at symfony/expression-language v8.1.15.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/expression-language Tests/Node/ConditionalNodeTest.php

use common::{assert_compile, assert_dump, assert_evaluate, c, no_functions, no_values};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_expression_language::ExpressionLanguage;
use php2rs_rustfony_expression_language::node::{ConditionalNode, Node};

use crate::common;

fn node(condition: bool) -> Node {
    Node::Conditional(ConditionalNode::new(c(condition), c(1), c(2)))
}

/// `new ConditionalNode($node = new ConstantNode(3), $node, new ConstantNode(2))`.
fn short() -> Node {
    Node::Conditional(ConditionalNode::short(c(3), c(2)))
}

#[test]
fn testEvaluate() {
    assert_evaluate(3, &short(), &no_values(), &no_functions());
    assert_evaluate(1, &node(true), &no_values(), &no_functions());
    assert_evaluate(2, &node(false), &no_values(), &no_functions());
}

#[test]
fn testCompile() {
    assert_compile("((3) ?: (2))", &short(), &no_functions());
    assert_compile("((true) ? (1) : (2))", &node(true), &no_functions());
    assert_compile("((false) ? (1) : (2))", &node(false), &no_functions());
}

#[test]
fn testDump() {
    assert_dump("(3 ?: 2)", &short());
    assert_dump("(true ? 1 : 2)", &node(true));
    assert_dump("(false ? 1 : 2)", &node(false));
}

#[test]
fn testToStringPrintsTheSharedNodeOfAShortTernaryOnce() {
    let node = short();

    assert_eq!(
        "ConditionalNode(\n    ConstantNode(value: 3)\n    ConstantNode(value: 2)\n)",
        node.to_string()
    );
    // `$node->nodes['expr2']` is still the node of `expr1`
    assert_eq!(node.children()[0], node.children()[1]);
}

#[test]
fn testToStringOfNestedShortTernaries() {
    let expression = format!("{}a{}", "(".repeat(20), " ?: b)".repeat(20));
    let names = PhpArray::list(["a", "b"].map(Value::from));
    let parsed = ExpressionLanguage::new()
        .parse(expression.as_str(), &names, 0)
        .unwrap();

    assert_eq!(60, parsed.nodes().to_string().matches('\n').count());
}
